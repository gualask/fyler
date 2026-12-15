#!/usr/bin/env node

// Checks the dependency direction of the Rust backend, as docs/architecture.md states it:
// the three groups, the modules among themselves, and the layers inside each module.

import fs from 'node:fs/promises';
import path from 'node:path';
import process from 'node:process';

const ROOT_DIR = process.cwd();
const SOURCE_DIR = path.join(ROOT_DIR, 'src-tauri', 'src');

const GROUPS = ['bootstrap', 'modules', 'shared'];
const ROOT_FILES = ['lib.rs', 'main.rs'];
const LAYERS = ['application', 'infrastructure', 'interfaces'];
const MODULE_ENTRIES = new Set([
    'mod.rs',
    'tests',
    'tests.rs',
    ...LAYERS,
    ...LAYERS.map((layer) => `${layer}.rs`),
]);

/** The other modules each module may use. A module that is not listed uses none. */
const MODULE_USES = {
    batch_compression: ['sources'],
    merge: ['sources'],
    page_composition: ['sources'],
};

/** The layers of its own module a layer may not use: the layers point inward. */
const OUTER_LAYERS = {
    application: ['infrastructure', 'interfaces'],
    infrastructure: ['interfaces'],
    interfaces: [],
};

const IDENTIFIER = '[A-Za-z_][A-Za-z0-9_]*';
const PATH_PATTERN = new RegExp(`\\b(?:crate|super|self)(?:::${IDENTIFIER})+`, 'g');
const USE_PATTERN = /\buse\s+([^;]+);/g;
const INLINE_MODULE_PATTERN = new RegExp(`\\bmod\\s+(${IDENTIFIER})\\s*$`);

function relativePath(filePath) {
    return path.relative(ROOT_DIR, filePath).split(path.sep).join('/');
}

async function collectRustFiles(directory) {
    const entries = await fs.readdir(directory, { withFileTypes: true });
    const files = [];

    for (const entry of entries) {
        const entryPath = path.join(directory, entry.name);
        if (entry.isDirectory()) {
            files.push(...(await collectRustFiles(entryPath)));
        } else if (entry.isFile() && entry.name.endsWith('.rs')) {
            files.push(entryPath);
        }
    }

    return files;
}

function blank(text) {
    return text.replace(/[^\n]/g, ' ');
}

function rawStringEnd(source, start) {
    const opening = source.slice(start).match(/^b?r(#*)"/);
    if (!opening) return null;
    const closing = `"${opening[1]}`;
    const end = source.indexOf(closing, start + opening[0].length);
    return end === -1 ? source.length : end + closing.length;
}

function blockCommentEnd(source, start) {
    let depth = 0;
    let index = start;
    while (index < source.length) {
        if (source.startsWith('/*', index)) {
            depth += 1;
            index += 2;
        } else if (source.startsWith('*/', index)) {
            depth -= 1;
            index += 2;
            if (depth === 0) return index;
        } else {
            index += 1;
        }
    }
    return source.length;
}

function quotedEnd(source, start) {
    let index = start + 1;
    while (index < source.length && source[index] !== '"') {
        index += source[index] === '\\' ? 2 : 1;
    }
    return Math.min(index + 1, source.length);
}

/** The end of a char literal that starts at `start`, or null when the quote opens a lifetime. */
function charLiteralEnd(source, start) {
    const literal = source.slice(start).match(/^'(?:\\(?:u\{[0-9A-Fa-f_]+\}|x[0-9A-Fa-f]{2}|.)|[^'\\\n])'/u);
    return literal ? start + literal[0].length : null;
}

/**
 * Replaces comments, strings and char literals with spaces, keeping every newline, so that what
 * is left is code and a position in it is the same position in the file.
 */
function codeOnly(source) {
    let code = '';
    let index = 0;

    while (index < source.length) {
        let end = null;
        const previous = index > 0 ? source[index - 1] : ' ';
        const startsWord = !/[A-Za-z0-9_]/.test(previous);

        if (source.startsWith('//', index)) {
            const newline = source.indexOf('\n', index);
            end = newline === -1 ? source.length : newline;
        } else if (source.startsWith('/*', index)) {
            end = blockCommentEnd(source, index);
        } else if (startsWord && /^b?r#*"/.test(source.slice(index, index + 80))) {
            end = rawStringEnd(source, index);
        } else if (source[index] === '"') {
            end = quotedEnd(source, index);
        } else if (source[index] === "'") {
            end = charLiteralEnd(source, index);
        }

        if (end === null) {
            code += source[index];
            index += 1;
        } else {
            code += blank(source.slice(index, end));
            index = end;
        }
    }

    return code;
}

/** The ranges of the modules written inline in a file, as `mod name { ... }`. */
function inlineModules(code) {
    const open = [];
    const ranges = [];

    for (let index = 0; index < code.length; index += 1) {
        if (code[index] === '{') {
            const declaration = code.slice(Math.max(0, index - 200), index).match(INLINE_MODULE_PATTERN);
            open.push({ name: declaration?.[1] ?? null, start: index });
        } else if (code[index] === '}') {
            const block = open.pop();
            if (block?.name) ranges.push({ name: block.name, start: block.start, end: index });
        }
    }

    return ranges.sort((left, right) => left.start - right.start);
}

function splitTopLevel(list) {
    const parts = [];
    let depth = 0;
    let current = '';

    for (const character of list) {
        if (character === '{') depth += 1;
        if (character === '}') depth -= 1;
        if (character === ',' && depth === 0) {
            parts.push(current);
            current = '';
        } else {
            current += character;
        }
    }

    parts.push(current);
    return parts.map((part) => part.trim()).filter(Boolean);
}

/** Every path a `use` tree names: `a::{b, c::d}` gives `a::b` and `a::c::d`. */
function expandUseTree(tree) {
    const text = tree.trim();
    const group = text.indexOf('{');
    if (group === -1) return [text.replace(/\s+as\s+.*$/, '').replace(/\s+/g, '')];

    const prefix = text.slice(0, group).replace(/\s+/g, '');
    const inner = text.slice(group + 1, text.lastIndexOf('}'));
    return splitTopLevel(inner).flatMap((part) => expandUseTree(part).map((expanded) => prefix + expanded));
}

/** The paths a file names that start from the crate root or from the module they are in. */
function namedPaths(code) {
    const paths = [];
    const withoutUses = code.replace(USE_PATTERN, (statement, tree, offset) => {
        for (const expanded of expandUseTree(tree)) {
            if (/^(?:crate|super|self)(?:::|$)/.test(expanded)) paths.push({ text: expanded, offset });
        }
        return blank(statement);
    });

    for (const match of withoutUses.matchAll(PATH_PATTERN)) {
        paths.push({ text: match[0], offset: match.index });
    }

    return paths;
}

/** The module a file is, as the segments after `crate`. */
function fileModulePath(file) {
    const segments = path.relative(SOURCE_DIR, file).split(path.sep);
    const last = segments.pop().replace(/\.rs$/, '');
    if (last !== 'mod' && !(segments.length === 0 && ROOT_FILES.includes(`${last}.rs`))) {
        segments.push(last);
    }
    return segments;
}

function resolvePath(text, currentModule) {
    const [first, ...rest] = text.split('::');
    const resolved = first === 'crate' ? [] : [...currentModule];
    if (first === 'super') resolved.pop();

    for (const segment of rest) {
        if (segment === 'super') resolved.pop();
        else if (segment !== 'self' && segment !== '*') resolved.push(segment);
    }

    return resolved;
}

function place(modulePath) {
    const [group, module, layer] = modulePath;
    if (!GROUPS.includes(group)) return { group: null };
    if (group !== 'modules') return { group };
    return { group, module: module ?? null, layer: LAYERS.includes(layer) ? layer : null };
}

/** Why `from` may not use `target`, or null when it may. */
function violation(from, target) {
    if (!from.group || !target.group) return null;

    if (from.group === 'shared' && target.group !== 'shared') {
        return `shared cannot use ${target.group}`;
    }
    if (from.group === 'modules' && target.group === 'bootstrap') {
        return 'a module cannot use bootstrap';
    }
    if (from.group !== 'modules' || target.group !== 'modules' || !target.module) return null;

    if (from.module !== target.module) {
        if (!(MODULE_USES[from.module] ?? []).includes(target.module)) {
            return `module ${from.module} cannot use module ${target.module}`;
        }
        if (target.layer === 'application' || target.layer === 'infrastructure') {
            return `module ${from.module} must use ${target.module} through what it exposes, not its ${target.layer}`;
        }
        return null;
    }

    if (from.layer && OUTER_LAYERS[from.layer].includes(target.layer)) {
        return `${from.layer} cannot use ${target.layer}: the layers of a module point inward`;
    }
    return null;
}

async function layoutViolations() {
    const violations = [];
    const allowedAtRoot = new Set([...GROUPS, ...ROOT_FILES]);

    for (const entry of await fs.readdir(SOURCE_DIR)) {
        if (!allowedAtRoot.has(entry)) {
            violations.push(`src-tauri/src/${entry}: the backend has three groups: ${GROUPS.join(', ')}`);
        }
    }

    const modulesDir = path.join(SOURCE_DIR, 'modules');
    for (const module of await fs.readdir(modulesDir, { withFileTypes: true })) {
        if (!module.isDirectory()) continue;
        for (const entry of await fs.readdir(path.join(modulesDir, module.name))) {
            if (!MODULE_ENTRIES.has(entry)) {
                violations.push(
                    `src-tauri/src/modules/${module.name}/${entry}: a module holds its layers (${LAYERS.join(', ')}) and its tests`,
                );
            }
        }
    }

    return violations;
}

async function main() {
    const violations = await layoutViolations();
    const files = await collectRustFiles(SOURCE_DIR);

    for (const file of files) {
        const source = await fs.readFile(file, 'utf8');
        const code = codeOnly(source);
        const modules = inlineModules(code);
        const fileModule = fileModulePath(file);
        const from = place(fileModule);

        for (const named of namedPaths(code)) {
            const enclosing = modules
                .filter((range) => range.start < named.offset && named.offset < range.end)
                .map((range) => range.name);
            const target = place(resolvePath(named.text, [...fileModule, ...enclosing]));
            const reason = violation(from, target);
            if (reason) {
                const line = code.slice(0, named.offset).split('\n').length;
                violations.push(`${relativePath(file)}:${line}: ${reason} (${named.text})`);
            }
        }
    }

    if (violations.length > 0) {
        console.error('Backend dependency boundary violations:');
        for (const entry of violations.sort()) console.error(`- ${entry}`);
        process.exitCode = 1;
        return;
    }

    console.log(`Backend dependency boundaries ok: ${files.length} Rust files checked.`);
}

main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
});
