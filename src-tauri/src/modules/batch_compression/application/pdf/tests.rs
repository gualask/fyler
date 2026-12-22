use std::collections::BTreeMap;
use std::sync::Arc;

use lopdf::encryption::crypt_filters::{Aes128CryptFilter, Aes256CryptFilter, CryptFilter};
use lopdf::{
    Document, EncryptionState, EncryptionVersion, Object, Permissions, Stream, dictionary,
};

use super::{
    MAX_PDF_SOURCE_BYTES, PdfInspection, PdfSkipReason, StandalonePdfRequest, StandalonePdfResult,
    compress_standalone_pdf, inspect_pdf, validate_source_byte_size,
};
use crate::shared::{
    pdf::preservation_tests::{feature_fixture, incremental_feature_bytes, non_image_objects},
    raster_compression::{CompressionPreset, JpegColor, encode_jpeg},
};

fn request(bytes: &[u8]) -> StandalonePdfRequest<'_> {
    StandalonePdfRequest {
        source_bytes: bytes,
        preset: CompressionPreset::Balanced,
        jpeg_quality: None,
    }
}

fn save(mut document: Document) -> anyhow::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    document.save_to(&mut bytes)?;
    Ok(bytes)
}

fn first_image_mut(document: &mut Document) -> &mut Stream {
    document
        .objects
        .values_mut()
        .find_map(|object| {
            let stream = object.as_stream_mut().ok()?;
            (stream
                .dict
                .get(b"Subtype")
                .ok()
                .and_then(|value| value.as_name().ok())
                == Some(b"Image".as_slice()))
            .then_some(stream)
        })
        .expect("image stream")
}

fn text_document_with_orphan_stream() -> anyhow::Result<Document> {
    let mut document = Document::with_version("1.4");
    let pages_id = document.new_object_id();
    let font_id = document.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let content = b"BT /F1 12 Tf 36 72 Td (Structural compression) Tj ET\n".repeat(2_048);
    let content_id = document.add_object(Stream::new(dictionary! {}, content));
    let page_id = document.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => content_id,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Resources" => dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        },
    });
    document.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Count" => 1,
            "Kids" => vec![page_id.into()],
        }),
    );
    let catalog_id = document.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    document.trailer.set("Root", catalog_id);
    document.add_object(Stream::new(
        dictionary! { "Type" => "OrphanFixture" },
        vec![91; 128 * 1_024],
    ));
    Ok(document)
}

/// One page showing a detailed JPEG, saved at the highest quality, below the resolution every
/// preset keeps.
fn page_with_a_low_resolution_jpeg() -> anyhow::Result<Vec<u8>> {
    const SIDE: u32 = 600;
    let mut seed = 0x2545_f491_u32;
    let pixels: Vec<u8> = (0..SIDE * SIDE * 3)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        })
        .collect();
    let jpeg = encode_jpeg(&pixels, SIDE, SIDE, JpegColor::Rgb, 100)?;

    let mut document = Document::with_version("1.4");
    let pages_id = document.new_object_id();
    let image_id = document.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => i64::from(SIDE),
            "Height" => i64::from(SIDE),
            "ColorSpace" => "DeviceRGB",
            "BitsPerComponent" => 8,
            "Filter" => "DCTDecode",
        },
        jpeg,
    ));
    let content_id = document.add_object(Stream::new(
        dictionary! {},
        b"q 500 0 0 500 56 146 cm /Im0 Do Q".to_vec(),
    ));
    let page_id = document.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => content_id,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Resources" => dictionary! {
            "XObject" => dictionary! { "Im0" => image_id },
        },
    });
    document.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Count" => 1,
            "Kids" => vec![page_id.into()],
        }),
    );
    let catalog_id = document.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    document.trailer.set("Root", catalog_id);
    save(document)
}

#[test]
fn a_chosen_quality_recompresses_a_jpeg_the_preset_would_not_resize() -> anyhow::Result<()> {
    let source = page_with_a_low_resolution_jpeg()?;

    let StandalonePdfResult::AlreadyOptimized(automatic) =
        compress_standalone_pdf(request(&source))
    else {
        anyhow::bail!("without a quality the image is within the preset and stays as it is");
    };
    assert_eq!(automatic.optimization.optimized, 0);

    let StandalonePdfResult::Compressed(chosen) = compress_standalone_pdf(StandalonePdfRequest {
        jpeg_quality: Some(85),
        ..request(&source)
    }) else {
        anyhow::bail!("a chosen quality should recompress the image");
    };
    assert_eq!(chosen.optimization.optimized, 1);
    Ok(())
}

#[test]
fn structural_cleanup_compresses_pdf_without_optimizable_images() -> anyhow::Result<()> {
    let source = save(text_document_with_orphan_stream()?)?;

    let StandalonePdfResult::Compressed(output) = compress_standalone_pdf(request(&source)) else {
        anyhow::bail!("structural cleanup should compress the text-only PDF");
    };

    assert_eq!(output.optimization.optimized, 0);
    assert!(output.bytes.len() * 100 <= source.len() * 95);
    let reloaded = Document::load_mem(&output.bytes)?;
    assert!(reloaded.objects.values().all(|object| {
        object
            .type_name()
            .ok()
            .is_none_or(|name| name != b"OrphanFixture")
    }));
    Ok(())
}

#[test]
fn direct_compression_preserves_non_image_objects_and_page_geometry() -> anyhow::Result<()> {
    let source = incremental_feature_bytes();
    let loaded_source = Document::load_mem(&source)?;
    let before = non_image_objects(&loaded_source);
    let before_pages = loaded_source.get_pages();

    let StandalonePdfResult::Compressed(output) = compress_standalone_pdf(request(&source)) else {
        anyhow::bail!("representative PDF should be compressed");
    };

    assert_eq!(output.page_count, Some(1));
    assert_eq!(output.optimization.optimized, 1);
    assert!(output.bytes.len() * 100 <= source.len() * 95);
    let reloaded = Document::load_mem(&output.bytes)?;
    assert_eq!(reloaded.get_pages(), before_pages);
    assert_eq!(non_image_objects(&reloaded), before);
    let catalog = reloaded.catalog()?;
    for key in [
        b"Outlines".as_slice(),
        b"AcroForm",
        b"Names",
        b"Metadata",
        b"StructTreeRoot",
        b"MarkInfo",
    ] {
        assert!(catalog.has(key));
    }
    Ok(())
}

#[test]
fn standalone_run_may_revisit_a_fyler_imported_image() -> anyhow::Result<()> {
    let mut document = feature_fixture();
    first_image_mut(&mut document)
        .dict
        .set("FylerImportedImage", true);
    let source = save(document)?;

    let StandalonePdfResult::Compressed(output) = compress_standalone_pdf(request(&source)) else {
        anyhow::bail!("a later standalone run should revisit imported images");
    };
    assert_eq!(output.optimization.optimized, 1);
    Ok(())
}

#[test]
fn final_file_guard_restores_original_bytes() -> anyhow::Result<()> {
    let mut document = feature_fixture();
    let bulk_id = document.add_object(Stream::new(
        dictionary! { "Type" => "EmbeddedFile", "Filter" => "DCTDecode" },
        vec![37; 4 * 1024 * 1024],
    ));
    document.catalog_mut()?.set("BulkFixture", bulk_id);
    let source = save(document)?;

    let StandalonePdfResult::AlreadyOptimized(output) = compress_standalone_pdf(request(&source))
    else {
        anyhow::bail!("final PDF saving below five percent must retain the source");
    };
    assert_eq!(output.bytes, source);
    assert_eq!(output.optimization.optimized, 1);
    Ok(())
}

fn signed_document() -> Document {
    let mut document = feature_fixture();
    document.add_object(dictionary! {
        "Type" => "Sig",
        "ByteRange" => vec![0.into(), 10.into(), 20.into(), 30.into()],
        "Contents" => Object::string_literal("signed"),
    });
    document
}

#[test]
fn signed_pdf_is_skipped_without_output() -> anyhow::Result<()> {
    let source = save(signed_document())?;

    assert!(matches!(
        compress_standalone_pdf(request(&source)),
        StandalonePdfResult::Skipped {
            reason: PdfSkipReason::DigitallySigned,
            page_count: Some(1)
        }
    ));
    Ok(())
}

/// Every way a PDF can be encrypted, from the oldest to the one of PDF 2.0.
#[derive(Debug, Clone, Copy)]
enum Cipher {
    Rc4With40Bits,
    Rc4With128Bits,
    Aes128,
    Aes256,
}

const CIPHERS: [Cipher; 4] = [
    Cipher::Rc4With40Bits,
    Cipher::Rc4With128Bits,
    Cipher::Aes128,
    Cipher::Aes256,
];

/// Printing is all a reader may do.
const PRINT_ONLY: Permissions = Permissions::PRINTABLE;

fn encrypted(
    mut document: Document,
    cipher: Cipher,
    user_password: &str,
) -> anyhow::Result<Vec<u8>> {
    let id = Object::string_literal([0x46; 16]);
    document
        .trailer
        .set("ID", Object::Array(vec![id.clone(), id]));
    let owner_password = "owner";
    let permissions = PRINT_ONLY;
    let filter_name = b"StdCF".to_vec();
    let crypt_filters =
        |filter: Arc<dyn CryptFilter>| BTreeMap::from([(filter_name.clone(), filter)]);
    let encryption = EncryptionState::try_from(match cipher {
        Cipher::Rc4With40Bits => EncryptionVersion::V1 {
            document: &document,
            owner_password,
            user_password,
            permissions,
        },
        Cipher::Rc4With128Bits => EncryptionVersion::V2 {
            document: &document,
            owner_password,
            user_password,
            key_length: 128,
            permissions,
        },
        Cipher::Aes128 => EncryptionVersion::V4 {
            document: &document,
            encrypt_metadata: true,
            crypt_filters: crypt_filters(Arc::new(Aes128CryptFilter)),
            stream_filter: filter_name.clone(),
            string_filter: filter_name.clone(),
            owner_password,
            user_password,
            permissions,
        },
        Cipher::Aes256 => EncryptionVersion::V5 {
            encrypt_metadata: true,
            crypt_filters: crypt_filters(Arc::new(Aes256CryptFilter)),
            file_encryption_key: &[0x5a; 32],
            stream_filter: filter_name.clone(),
            string_filter: filter_name.clone(),
            owner_password,
            user_password,
            permissions,
        },
    })?;
    document.encrypt(&encryption)?;
    save(document)
}

/// The dictionary that holds the passwords and the restrictions of a PDF that opens without one.
fn protection(document: &Document) -> anyhow::Result<lopdf::Dictionary> {
    let state = document
        .encryption_state
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("the PDF is not protected"))?;
    Ok(state.encode()?)
}

#[test]
fn a_pdf_that_only_restricts_its_readers_is_compressed_and_keeps_its_protection()
-> anyhow::Result<()> {
    for cipher in CIPHERS {
        let source = encrypted(feature_fixture(), cipher, "")?;
        let loaded_source = Document::load_mem(&source)?;

        let StandalonePdfResult::Compressed(output) = compress_standalone_pdf(request(&source))
        else {
            anyhow::bail!("{cipher:?}: a PDF that opens should be compressed");
        };

        assert_eq!(output.page_count, Some(1), "{cipher:?}");
        assert_eq!(output.optimization.optimized, 1, "{cipher:?}");
        let reloaded = Document::load_mem(&output.bytes)?;
        assert_eq!(
            protection(&reloaded)?,
            protection(&loaded_source)?,
            "{cipher:?}"
        );
        assert_eq!(
            non_image_objects(&reloaded),
            non_image_objects(&loaded_source),
            "{cipher:?}"
        );
    }
    Ok(())
}

#[test]
fn a_pdf_that_needs_a_password_is_skipped_without_a_page_count() -> anyhow::Result<()> {
    for cipher in CIPHERS {
        let source = encrypted(feature_fixture(), cipher, "required")?;

        assert!(
            matches!(
                compress_standalone_pdf(request(&source)),
                StandalonePdfResult::Skipped {
                    reason: PdfSkipReason::Protected,
                    page_count: None
                }
            ),
            "{cipher:?}"
        );
        assert_eq!(
            inspect_pdf(&source)?,
            PdfInspection {
                page_count: None,
                skip_reason: Some(PdfSkipReason::Protected)
            },
            "{cipher:?}"
        );
    }
    Ok(())
}

#[test]
fn a_signed_pdf_is_skipped_as_signed_also_when_it_restricts_its_readers() -> anyhow::Result<()> {
    let source = encrypted(signed_document(), Cipher::Aes128, "")?;

    assert_eq!(
        inspect_pdf(&source)?,
        PdfInspection {
            page_count: Some(1),
            skip_reason: Some(PdfSkipReason::DigitallySigned)
        }
    );
    Ok(())
}

#[test]
fn an_image_that_cannot_be_optimized_is_counted_and_stays_as_it_was() -> anyhow::Result<()> {
    let mut document = Document::load_mem(&page_with_a_low_resolution_jpeg()?)?;
    let damaged = b"not a JPEG".to_vec();
    first_image_mut(&mut document).set_content(damaged.clone());
    let source = save(document)?;

    let result = compress_standalone_pdf(StandalonePdfRequest {
        jpeg_quality: Some(85),
        ..request(&source)
    });

    let (StandalonePdfResult::Compressed(output) | StandalonePdfResult::AlreadyOptimized(output)) =
        result
    else {
        anyhow::bail!("one damaged image should not stop the PDF");
    };
    assert_eq!(output.optimization.failed_non_fatal, 1);
    let mut reloaded = Document::load_mem(&output.bytes)?;
    assert_eq!(first_image_mut(&mut reloaded).content, damaged);
    Ok(())
}

#[test]
fn over_limit_embedded_raster_is_retained_as_risky() -> anyhow::Result<()> {
    let mut document = feature_fixture();
    let image = first_image_mut(&mut document);
    image.dict.set("Width", 32_769);
    image.dict.set("Filter", "DCTDecode");
    let source = save(document)?;

    let StandalonePdfResult::AlreadyOptimized(output) = compress_standalone_pdf(request(&source))
    else {
        anyhow::bail!("risky image should leave the PDF unchanged");
    };
    assert_eq!(output.bytes, source);
    assert_eq!(output.optimization.skipped_risky, 1);
    Ok(())
}

#[test]
fn invalid_pdf_is_reported_as_failed() {
    assert!(matches!(
        compress_standalone_pdf(request(b"%PDF-1.7\ninvalid")),
        StandalonePdfResult::Failed
    ));
}

#[test]
fn source_size_limits_are_exact_without_allocating_the_boundary() {
    assert!(validate_source_byte_size(MAX_PDF_SOURCE_BYTES).is_ok());
    assert!(validate_source_byte_size(MAX_PDF_SOURCE_BYTES + 1).is_err());
    assert!(validate_source_byte_size(0).is_err());
}
