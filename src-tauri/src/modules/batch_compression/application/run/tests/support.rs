use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use lopdf::{Dictionary, Document, Object, Stream, dictionary};

use super::*;

#[derive(Clone, Default)]
pub(super) struct MemoryFileSystem {
    pub(super) state: Arc<Mutex<MemoryState>>,
}

#[derive(Default)]
pub(super) struct MemoryState {
    pub(super) directories: HashSet<PathBuf>,
    pub(super) files: HashMap<PathBuf, Vec<u8>>,
    pub(super) occupy_on_create: HashSet<PathBuf>,
    pub(super) reported_sizes: HashMap<PathBuf, u64>,
    pub(super) unremovable: HashSet<PathBuf>,
}

impl MemoryFileSystem {
    pub(super) fn with_destination(path: &str) -> Self {
        let filesystem = Self::default();
        filesystem
            .state
            .lock()
            .unwrap()
            .directories
            .insert(PathBuf::from(path));
        filesystem
    }

    pub(super) fn put(&self, path: &str, bytes: Vec<u8>) {
        self.state
            .lock()
            .unwrap()
            .files
            .insert(PathBuf::from(path), bytes);
    }

    pub(super) fn add_destination(&self, path: &str) {
        self.state
            .lock()
            .unwrap()
            .directories
            .insert(PathBuf::from(path));
    }

    pub(super) fn get(&self, path: &str) -> Option<Vec<u8>> {
        self.state
            .lock()
            .unwrap()
            .files
            .get(Path::new(path))
            .cloned()
    }

    pub(super) fn occupy_on_create(&self, path: &str) {
        self.state
            .lock()
            .unwrap()
            .occupy_on_create
            .insert(PathBuf::from(path));
    }

    /// Makes a source read as larger than any limit, without holding that many bytes.
    pub(super) fn report_as_oversized(&self, path: &str) {
        self.report_size(path, u64::MAX);
    }

    /// Makes a source read as being of a given size, without holding that many bytes.
    pub(super) fn report_size(&self, path: &str, bytes: u64) {
        self.state
            .lock()
            .unwrap()
            .reported_sizes
            .insert(PathBuf::from(path), bytes);
    }

    pub(super) fn refuse_to_remove(&self, path: &str) {
        self.state
            .lock()
            .unwrap()
            .unremovable
            .insert(PathBuf::from(path));
    }
}

impl BatchFileSystem for MemoryFileSystem {
    fn is_directory(&self, path: &Path) -> bool {
        self.state.lock().unwrap().directories.contains(path)
    }

    fn exists(&self, path: &Path) -> bool {
        self.state.lock().unwrap().files.contains_key(path)
    }

    fn read_prefix(&self, path: &Path, max_bytes: usize) -> anyhow::Result<Vec<u8>> {
        let state = self.state.lock().unwrap();
        let bytes = state
            .files
            .get(path)
            .ok_or_else(|| anyhow::anyhow!("source missing"))?;
        Ok(bytes[..bytes.len().min(max_bytes)].to_vec())
    }

    fn source_size(&self, path: &Path) -> Result<u64, SourceReadError> {
        let state = self.state.lock().unwrap();
        let bytes = state.files.get(path).ok_or(SourceReadError::Unreadable)?;
        Ok(state
            .reported_sizes
            .get(path)
            .copied()
            .unwrap_or(bytes.len() as u64))
    }

    fn read_limited(&self, path: &Path, max_bytes: u64) -> Result<Vec<u8>, SourceReadError> {
        if self.source_size(path)? > max_bytes {
            return Err(SourceReadError::TooLarge);
        }
        Ok(self.state.lock().unwrap().files[path].clone())
    }

    fn commit(&self, path: &Path, bytes: &[u8], mode: OutputCommitMode) -> anyhow::Result<()> {
        let mut state = self.state.lock().unwrap();
        if mode == OutputCommitMode::CreateNew && state.occupy_on_create.remove(path) {
            state.files.insert(path.to_path_buf(), b"intruder".to_vec());
        }
        if mode == OutputCommitMode::CreateNew && state.files.contains_key(path) {
            anyhow::bail!("occupied");
        }
        state.files.insert(path.to_path_buf(), bytes.to_vec());
        Ok(())
    }

    fn remove_owned(&self, path: &Path) -> anyhow::Result<()> {
        let mut state = self.state.lock().unwrap();
        anyhow::ensure!(!state.unremovable.contains(path), "removal refused");
        state.files.remove(path);
        Ok(())
    }
}

pub(super) fn png(seed: u8) -> Vec<u8> {
    let mut image = RgbImage::new(48, 48);
    for (index, pixel) in image.pixels_mut().enumerate() {
        *pixel = Rgb([
            seed.wrapping_add(index as u8),
            (index / 3) as u8,
            (index / 7) as u8,
        ]);
    }
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(image)
        .write_to(&mut bytes, ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

pub(super) fn jpeg() -> Vec<u8> {
    let image = DynamicImage::ImageRgb8(RgbImage::from_pixel(48, 48, Rgb([30, 60, 90])));
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Jpeg).unwrap();
    bytes.into_inner()
}

pub(super) fn pdf(signed: bool) -> Vec<u8> {
    let mut document = one_page_document(Vec::new());
    if signed {
        document.add_object(dictionary! {
            "Type" => "Sig",
            "ByteRange" => vec![0.into(), 10.into(), 20.into(), 30.into()],
            "Contents" => Object::string_literal("signed"),
        });
    }
    saved(document)
}

/// One page that shows as many images as asked, each larger than any preset keeps it.
pub(super) fn pdf_with_images(count: usize) -> Vec<u8> {
    let samples = (0..IMAGE_SIDE * IMAGE_SIDE * 3)
        .map(|index| (index / 7) as u8)
        .collect();
    pdf_with_image_streams(count, Stream::new(image_dictionary(), samples))
}

/// The same page, with images whose data cannot be decoded.
pub(super) fn pdf_with_damaged_images(count: usize) -> Vec<u8> {
    let mut dictionary = image_dictionary();
    dictionary.set("Filter", "DCTDecode");
    pdf_with_image_streams(count, Stream::new(dictionary, b"not a JPEG".to_vec()))
}

/// The side of the images, drawn two inches wide.
const IMAGE_SIDE: usize = 600;

fn image_dictionary() -> Dictionary {
    dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => IMAGE_SIDE as i64,
        "Height" => IMAGE_SIDE as i64,
        "ColorSpace" => "DeviceRGB",
        "BitsPerComponent" => 8,
    }
}

fn pdf_with_image_streams(count: usize, image: Stream) -> Vec<u8> {
    saved(one_page_document(vec![image; count]))
}

fn saved(mut document: Document) -> Vec<u8> {
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    bytes
}

fn one_page_document(images: Vec<Stream>) -> Document {
    let mut document = Document::with_version("1.5");
    let pages_id = document.new_object_id();
    let mut resources = Dictionary::new();
    let mut content = String::new();
    for (index, image) in images.into_iter().enumerate() {
        resources.set(format!("Im{index}"), document.add_object(image));
        content.push_str(&format!("q 144 0 0 144 10 10 cm /Im{index} Do Q\n"));
    }
    let content_id = document.add_object(Stream::new(dictionary! {}, content.into_bytes()));
    let page_id = document.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 200.into(), 300.into()],
        "Resources" => dictionary! { "XObject" => resources },
        "Contents" => content_id,
    });
    document.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let catalog_id = document.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    document.trailer.set("Root", catalog_id);
    document
}

pub(super) fn settings(mode: StandaloneImageOutputMode) -> BatchCompressionSettings {
    BatchCompressionSettings {
        preset: CompressionPreset::Balanced,
        image_output_mode: mode,
        jpeg_quality: None,
        jpeg_background: [255, 255, 255],
    }
}

pub(super) fn request(
    files: &[(&str, &str)],
    mode: StandaloneImageOutputMode,
) -> BatchCompressionRequest {
    BatchCompressionRequest {
        destination_path: "destination".to_string(),
        files: files
            .iter()
            .map(|(source_id, source_path)| BatchFileRequest {
                source_id: (*source_id).to_string(),
                source_path: (*source_path).to_string(),
            })
            .collect(),
        settings: settings(mode),
    }
}
