use anyhow::Result;
use jpeg_encoder::{ColorType, Encoder};
use lopdf::{
    Dictionary, Document as PdfDoc, Object, Stream, content::Content, content::Operation,
    dictionary,
};
use std::fs::{self, File};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use super::{OptimizationOptions, cleanup_document, optimize_images, save_document};
use crate::shared::raster_compression::{RasterColor, decode_jpeg};

#[path = "tests/roundtrip.rs"]
mod roundtrip;

fn image_stream(
    color_space: &[u8],
    width: u32,
    height: u32,
    content: Vec<u8>,
    filter: Option<&[u8]>,
    extra_dict: Dictionary,
) -> Stream {
    let mut dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => width as i64,
        "Height" => height as i64,
        "BitsPerComponent" => 8,
        "ColorSpace" => Object::Name(color_space.to_vec()),
    };
    dict.extend(&extra_dict);
    if let Some(filter) = filter {
        dict.set("Filter", Object::Name(filter.to_vec()));
    }
    Stream::new(dict, content)
}

fn page_doc(image_stream: Stream, draw_width_pt: f32, draw_height_pt: f32) -> PdfDoc {
    let mut doc = PdfDoc::with_version("1.4");
    let pages_id = doc.new_object_id();
    let image_id = doc.add_object(image_stream);
    let content = Content {
        operations: vec![
            Operation::new("q", vec![]),
            Operation::new(
                "cm",
                vec![
                    draw_width_pt.into(),
                    0.into(),
                    0.into(),
                    draw_height_pt.into(),
                    0.into(),
                    0.into(),
                ],
            ),
            Operation::new("Do", vec![Object::Name(b"Im0".to_vec())]),
            Operation::new("Q", vec![]),
        ],
    };
    let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => content_id,
        "MediaBox" => vec![0.into(), 0.into(), draw_width_pt.into(), draw_height_pt.into()],
        "Resources" => dictionary! {
            "XObject" => dictionary! {
                "Im0" => image_id,
            }
        }
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Count" => 1,
            "Kids" => vec![page_id.into()],
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc
}

fn first_image_stream(doc: &PdfDoc) -> &Stream {
    doc.objects
        .values()
        .find_map(|object| {
            let stream = object.as_stream().ok()?;
            let subtype = stream.dict.get(b"Subtype").ok()?.as_name().ok()?;
            (subtype == b"Image").then_some(stream)
        })
        .expect("stream present")
}

/// The image drawn by the page of a `page_doc`.
fn page_image_id(doc: &PdfDoc) -> lopdf::ObjectId {
    let page = doc.get_pages()[&1];
    doc.get_page_images(page).expect("page images")[0].id
}

fn temp_output_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "fyler-optimize-{}-{}.pdf",
        label,
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ))
}

fn saved_document_bytes(doc: &mut PdfDoc, label: &str) -> Result<Vec<u8>> {
    let output = temp_output_path(label);
    let mut file = File::create(&output)?;
    save_document(doc, &mut file)?;
    drop(file);
    Ok(fs::read(output)?)
}

fn contains_object_stream(bytes: &[u8]) -> bool {
    bytes.windows(7).any(|window| window == b"/ObjStm")
}

#[test]
fn has_optimization_work_detects_target_dpi_only() {
    assert!(super::has_optimization_work(&OptimizationOptions {
        jpeg_quality: None,
        target_dpi: Some(170),
    }));
}

#[test]
fn target_dpi_resizes_based_on_drawn_size() -> Result<()> {
    let mut doc = page_doc(
        image_stream(
            b"DeviceRGB",
            1800,
            1800,
            vec![200; 1800 * 1800 * 3],
            None,
            Dictionary::new(),
        ),
        432.0,
        432.0,
    );

    let summary = optimize_images(
        &mut doc,
        &OptimizationOptions {
            jpeg_quality: None,
            target_dpi: Some(150),
        },
    )?;

    let stream = first_image_stream(&doc);
    assert_eq!(summary.optimized, 1);
    assert_eq!(stream.dict.get(b"Width")?.as_i64()?, 900);
    assert_eq!(stream.dict.get(b"Height")?.as_i64()?, 900);
    assert_eq!(stream.dict.get(b"Filter")?.as_name()?, b"DCTDecode");
    Ok(())
}

#[test]
fn target_dpi_reencodes_large_raw_images_even_without_resize() -> Result<()> {
    let raw = vec![180; 1600 * 900 * 3];
    let original_size = raw.len();
    let mut doc = page_doc(
        image_stream(b"DeviceRGB", 1600, 900, raw, None, Dictionary::new()),
        595.0,
        335.0,
    );

    let summary = optimize_images(
        &mut doc,
        &OptimizationOptions {
            jpeg_quality: None,
            target_dpi: Some(170),
        },
    )?;

    let stream = first_image_stream(&doc);
    assert_eq!(summary.optimized, 1);
    assert_eq!(stream.dict.get(b"Width")?.as_i64()?, 1600);
    assert_eq!(stream.dict.get(b"Height")?.as_i64()?, 900);
    assert_eq!(stream.dict.get(b"Filter")?.as_name()?, b"DCTDecode");
    assert!(stream.content.len() < original_size / 4);
    Ok(())
}

/// A PDF can keep the row filters of a PNG, which add a byte to every row.
#[test]
fn images_with_png_row_filters_are_optimized() -> Result<()> {
    const GRAY: u8 = 100;
    const GRAIN: u8 = 12;
    let (width, height) = (300_u32, 200_u32);
    // A grain over the flat color makes the JPEG worth keeping.
    let mut seed = 0x2545_f491_u32;
    let samples: Vec<u8> = (0..width * height)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            GRAY + (seed >> 24) as u8 % GRAIN
        })
        .collect();
    let mut rows = Vec::new();
    for row in samples.chunks(width as usize) {
        // The Sub filter stores each sample as its difference from the one on its left.
        rows.extend([1, row[0]]);
        rows.extend(row.windows(2).map(|pair| pair[1].wrapping_sub(pair[0])));
    }
    let mut stream = image_stream(
        b"DeviceGray",
        width,
        height,
        rows,
        None,
        dictionary! {
            "DecodeParms" => dictionary! {
                "Predictor" => 15,
                "Colors" => 1,
                "Columns" => i64::from(width),
            },
        },
    );
    stream.compress()?;
    let mut doc = page_doc(stream, 72.0, 48.0);

    let summary = optimize_images(
        &mut doc,
        &OptimizationOptions {
            jpeg_quality: Some(60),
            target_dpi: None,
        },
    )?;

    assert_eq!((summary.optimized, summary.failed_non_fatal), (1, 0));
    let stream = first_image_stream(&doc);
    assert!(!stream.dict.has(b"DecodeParms"));
    let rewritten = decode_jpeg(&stream.content, RasterColor::Gray, None)?;
    assert!(
        rewritten
            .data()
            .iter()
            .all(|sample| sample.abs_diff(GRAY) <= 2 * GRAIN)
    );
    Ok(())
}

/// The samples of a mask say how opaque something else is: a loss that a picture hides would show
/// as specks around it.
#[test]
fn images_used_as_transparency_stay_as_they_are() -> Result<()> {
    let mut seed = 0x2545_f491_u32;
    let mut grainy = |components: usize| -> Vec<u8> {
        (0..400 * 400 * components)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .collect()
    };
    let mut image = |color_space: &[u8], components| {
        let samples = grainy(components);
        image_stream(color_space, 400, 400, samples, None, Dictionary::new())
    };
    let soft_mask = image(b"DeviceGray", 1);
    let mut doc = page_doc(image(b"DeviceRGB", 3), 72.0, 72.0);
    let picture = page_image_id(&doc);

    // The soft mask of an image.
    let soft_mask = doc.add_object(soft_mask);
    let page_image = doc.get_object_mut(picture)?.as_stream_mut()?;
    page_image.dict.set("SMask", soft_mask);

    // An image drawn by the group that a graphics state uses as its soft mask.
    let drawn_by_mask = doc.add_object(image(b"DeviceGray", 1));
    let inner_form = doc.add_object(Stream::new(
        dictionary! {
            "Subtype" => "Form",
            "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => drawn_by_mask } },
        },
        b"/Im0 Do".to_vec(),
    ));
    let group = doc.add_object(Stream::new(
        dictionary! {
            "Subtype" => "Form",
            // Some programs list everything the document shows in the resources of every form.
            "Resources" => dictionary! {
                "XObject" => dictionary! { "Fm0" => inner_form, "Im0" => picture },
            },
        },
        b"/Fm0 Do".to_vec(),
    ));
    doc.add_object(dictionary! {
        "ExtGState" => dictionary! {
            "Gs0" => dictionary! {
                "SMask" => dictionary! { "S" => "Luminosity", "G" => group },
            },
        },
    });
    let before = doc.clone();

    let summary = optimize_images(
        &mut doc,
        &OptimizationOptions {
            jpeg_quality: Some(60),
            target_dpi: None,
        },
    )?;

    assert_eq!((summary.optimized, summary.failed_non_fatal), (1, 0));
    assert_ne!(doc.objects[&picture], before.objects[&picture]);
    for (id, object) in before.objects.iter().filter(|(id, _)| **id != picture) {
        assert_eq!(&doc.objects[id], object, "{id:?}");
    }
    Ok(())
}

/// An image whose right side is hidden, and black as programs leave it.
fn half_hidden_doc(side: u32, visible: u32) -> Result<PdfDoc> {
    const GRAIN: u32 = 12;
    let mut samples = Vec::new();
    let mut opacity = Vec::new();
    for index in 0..side * side {
        let shown = index % side < visible;
        let grain = (index * 7919 % GRAIN) as u8;
        opacity.push(if shown { 255 } else { 0 });
        samples.extend([200, 160, 90].map(|sample| if shown { sample + grain } else { 0 }));
    }
    let plain = Dictionary::new;
    let image = image_stream(b"DeviceRGB", side, side, samples, None, plain());
    let mut doc = page_doc(image, 72.0, 72.0);
    let mask = image_stream(b"DeviceGray", side, side, opacity, None, plain());
    let mask = doc.add_object(mask);
    let image = page_image_id(&doc);
    let image = doc.get_object_mut(image)?.as_stream_mut()?;
    image.dict.set("SMask", mask);
    Ok(doc)
}

/// A JPEG and a smaller size mix neighboring pixels: the hidden ones must not show at the border.
#[test]
fn what_a_soft_mask_shows_keeps_its_color_up_to_the_border() -> Result<()> {
    // Borders inside a block of the JPEG, where its pixels mix.
    for (side, visible, target_dpi, output_side) in
        [(128, 60, None, 128), (600, 281, Some(300), 300)]
    {
        let mut doc = half_hidden_doc(side, visible)?;
        let options = OptimizationOptions {
            jpeg_quality: Some(60),
            target_dpi,
        };

        assert_eq!(optimize_images(&mut doc, &options)?.optimized, 1);

        let image = doc.get_object(page_image_id(&doc))?.as_stream()?;
        assert!(image.dict.has(b"SMask"));
        let raster = decode_jpeg(&image.content, RasterColor::Rgb, None)?;
        assert_eq!(raster.width(), output_side);
        let last_visible = visible * output_side / side - 1;
        for y in 0..output_side {
            let index = ((y * output_side + last_visible) * 3) as usize;
            let pixel = &raster.data()[index..index + 3];
            assert!(
                pixel
                    .iter()
                    .zip([200, 160, 90])
                    .all(|(sample, color)| sample.abs_diff(color) <= 24),
                "row {y} of {output_side}: {pixel:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn images_whose_mask_says_more_than_opacity_stay_as_they_are() -> Result<()> {
    type Change = fn(&mut Dictionary, &mut Dictionary);
    let changes: [(&str, Change); 5] = [
        ("colors mixed with a background", |_, mask| {
            mask.set("Matte", vec![0.into(), 0.into(), 0.into()]);
        }),
        ("opacity read the other way round", |_, mask| {
            mask.set("Decode", vec![1.into(), 0.into()]);
        }),
        ("another size", |_, mask| mask.set("Width", 64)),
        ("another depth", |_, mask| mask.set("BitsPerComponent", 1)),
        ("a hidden color", |image, _| {
            image.set("Mask", vec![Object::Integer(0); 6]);
        }),
    ];
    for (case, change) in changes {
        let mut doc = half_hidden_doc(128, 60)?;
        let image_id = page_image_id(&doc);
        let mut image = doc.get_object(image_id)?.as_stream()?.dict.clone();
        let mask_id = image.get(b"SMask")?.as_reference()?;
        let mut mask = doc.get_object(mask_id)?.as_stream()?.dict.clone();
        change(&mut image, &mut mask);
        doc.get_object_mut(image_id)?.as_stream_mut()?.dict = image;
        doc.get_object_mut(mask_id)?.as_stream_mut()?.dict = mask;
        let before = doc.get_object(image_id)?.clone();

        let options = OptimizationOptions {
            jpeg_quality: Some(60),
            target_dpi: None,
        };
        let summary = optimize_images(&mut doc, &options)?;

        assert_eq!(
            (summary.optimized, summary.failed_non_fatal),
            (0, 0),
            "{case}"
        );
        assert_eq!(doc.get_object(image_id)?, &before, "{case}");
    }
    Ok(())
}

#[test]
fn optimizes_cmyk_jpeg_streams() -> Result<()> {
    let width: u16 = 32;
    let height: u16 = 32;
    let mut jpeg = Vec::new();
    let raw = [0, 255, 255, 0, 255, 0, 255, 0].repeat(usize::from((width * height) / 2));
    Encoder::new(&mut jpeg, 95).encode(&raw, width, height, ColorType::Cmyk)?;

    let mut doc = page_doc(
        image_stream(
            b"DeviceCMYK",
            u32::from(width),
            u32::from(height),
            jpeg,
            Some(b"DCTDecode"),
            Dictionary::new(),
        ),
        72.0,
        72.0,
    );

    let summary = optimize_images(
        &mut doc,
        &OptimizationOptions {
            jpeg_quality: Some(70),
            target_dpi: None,
        },
    )?;

    let stream = first_image_stream(&doc);
    assert_eq!(summary.optimized, 1);
    assert_eq!(stream.dict.get(b"ColorSpace")?.as_name()?, b"DeviceCMYK");
    assert_eq!(stream.dict.get(b"Filter")?.as_name()?, b"DCTDecode");
    assert_eq!(stream.dict.get(b"Width")?.as_i64()?, i64::from(width));
    assert_eq!(stream.dict.get(b"Height")?.as_i64()?, i64::from(height));
    Ok(())
}

/// A PDF reads the samples of a CMYK stream as ink, whichever filter the stream has: an image keeps
/// its colors only when the samples read after the rewrite are those that were there before.
#[test]
fn cmyk_images_keep_their_samples_when_they_become_jpeg() -> Result<()> {
    const SAMPLES: [u8; 4] = [225, 25, 60, 15];
    const GRAIN: u8 = 12;
    let (width, height) = (128_u16, 128_u16);
    // A grain over the flat color makes the lower JPEG quality worth keeping.
    let raw: Vec<u8> = (0..usize::from(width) * usize::from(height) * 4)
        .map(|index| SAMPLES[index % 4] + (index / 4 * 7919 % usize::from(GRAIN)) as u8)
        .collect();
    let inverted: Vec<u8> = raw.iter().map(|sample| 255 - sample).collect();
    let mut jpeg = Vec::new();
    // The encoder stores CMYK inverted.
    Encoder::new(&mut jpeg, 100).encode(&inverted, width, height, ColorType::Cmyk)?;

    for (source, content, filter) in [
        ("raw", raw, None),
        ("jpeg", jpeg, Some(b"DCTDecode".as_slice())),
    ] {
        let mut doc = page_doc(
            image_stream(
                b"DeviceCMYK",
                u32::from(width),
                u32::from(height),
                content,
                filter,
                Dictionary::new(),
            ),
            72.0,
            72.0,
        );

        let summary = optimize_images(
            &mut doc,
            &OptimizationOptions {
                jpeg_quality: Some(80),
                target_dpi: None,
            },
        )?;

        let stream = first_image_stream(&doc);
        assert_eq!(summary.optimized, 1, "{source}");
        assert_eq!(stream.dict.get(b"Filter")?.as_name()?, b"DCTDecode");
        let rewritten = decode_jpeg(&stream.content, RasterColor::Cmyk, None)?;
        for pixel in rewritten.data().as_chunks::<4>().0 {
            assert!(
                (0..4).all(|channel| pixel[channel].abs_diff(SAMPLES[channel]) <= 2 * GRAIN),
                "{source}: the image reads {pixel:?} instead of {SAMPLES:?}"
            );
        }
    }
    Ok(())
}

/// The JPEG encoder mixes the channels as those of a picture: Lab samples would lose detail.
#[test]
fn images_with_a_lab_profile_stay_as_they_are() -> Result<()> {
    for (range, optimized) in [
        (vec![0, 100, -128, 127, -128, 127], 0),
        (vec![0, 1, 0, 1, 0, 1], 1),
    ] {
        let samples = [200, 60, 30].repeat(128 * 128);
        let image = image_stream(b"", 128, 128, samples, None, Dictionary::new());
        let mut doc = page_doc(image, 72.0, 72.0);
        let range: Vec<Object> = range.into_iter().map(Object::Integer).collect();
        let profile = doc.add_object(Stream::new(
            dictionary! { "N" => 3, "Range" => range },
            b"profile".to_vec(),
        ));
        let image = page_image_id(&doc);
        doc.get_object_mut(image)?
            .as_stream_mut()?
            .dict
            .set("ColorSpace", vec!["ICCBased".into(), profile.into()]);

        let summary = optimize_images(
            &mut doc,
            &OptimizationOptions {
                jpeg_quality: Some(80),
                target_dpi: None,
            },
        )?;

        assert_eq!(summary.optimized, optimized);
        assert_eq!(summary.failed_non_fatal, 0);
    }
    Ok(())
}

/// The profile says what the samples look like: an image keeps its colors only when both the
/// profile and the samples are those that were there before.
#[test]
fn images_with_a_color_profile_keep_it_and_their_samples() -> Result<()> {
    const GRAIN: u8 = 12;
    let (width, height) = (128_u16, 128_u16);
    for (color, encoded_as, samples) in [
        (RasterColor::Gray, ColorType::Luma, vec![90]),
        (RasterColor::Rgb, ColorType::Rgb, vec![200, 60, 30]),
        (RasterColor::Cmyk, ColorType::Cmyk, vec![225, 25, 60, 15]),
    ] {
        let channels = samples.len();
        // A grain over the flat color makes the lower JPEG quality worth keeping.
        let raw: Vec<u8> = (0..usize::from(width) * usize::from(height) * channels)
            .map(|index| {
                let grain = index / channels * 7919 % usize::from(GRAIN);
                samples[index % channels] + grain as u8
            })
            .collect();
        // The encoder stores CMYK inverted.
        let stored: Vec<u8> = match color {
            RasterColor::Cmyk => raw.iter().map(|sample| 255 - sample).collect(),
            _ => raw.clone(),
        };
        let mut jpeg = Vec::new();
        Encoder::new(&mut jpeg, 100).encode(&stored, width, height, encoded_as)?;

        for (content, filter) in [(raw, None), (jpeg, Some(b"DCTDecode".as_slice()))] {
            for shared in [false, true] {
                let case = format!("{color:?}, filter {filter:?}, shared {shared}");
                let (w, h) = (u32::from(width), u32::from(height));
                let image = image_stream(b"", w, h, content.clone(), filter, Dictionary::new());
                let mut doc = page_doc(image, 72.0, 72.0);
                let profile = doc.add_object(Stream::new(
                    dictionary! { "N" => channels as i64 },
                    b"profile".to_vec(),
                ));
                let mut color_space = Object::Array(vec!["ICCBased".into(), profile.into()]);
                if shared {
                    color_space = doc.add_object(color_space).into();
                }
                let image = page_image_id(&doc);
                doc.get_object_mut(image)?
                    .as_stream_mut()?
                    .dict
                    .set("ColorSpace", color_space.clone());

                let summary = optimize_images(
                    &mut doc,
                    &OptimizationOptions {
                        jpeg_quality: Some(80),
                        target_dpi: None,
                    },
                )?;

                assert_eq!(summary.optimized, 1, "{case}");
                let stream = first_image_stream(&doc);
                assert_eq!(stream.dict.get(b"ColorSpace")?, &color_space, "{case}");
                assert_eq!(stream.dict.get(b"Filter")?.as_name()?, b"DCTDecode");
                let rewritten = decode_jpeg(&stream.content, color, None)?;
                for (index, sample) in rewritten.data().iter().enumerate() {
                    let expected = samples[index % channels];
                    assert!(
                        sample.abs_diff(expected) <= 2 * GRAIN,
                        "{case}: a sample reads {sample} instead of {expected}"
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn a_jpeg_is_rewritten_only_when_the_pdf_agrees_on_how_its_colors_are_stored() -> Result<()> {
    let jpeg = |color: ColorType, pixel: &[u8]| -> Result<Vec<u8>> {
        let mut jpeg = Vec::new();
        Encoder::new(&mut jpeg, 100).encode(&pixel.repeat(400 * 400), 400, 400, color)?;
        Ok(jpeg)
    };
    let differences = jpeg(ColorType::Rgb, &[200, 60, 30])?;
    let ink = jpeg(ColorType::Cmyk, &[200, 60, 30, 0])?;

    for (color_space, content, transform, rewritten) in [
        (b"DeviceRGB".as_slice(), &differences, 1, true),
        // A reader takes these samples for plain RGB: the JPEG alone does not tell.
        (b"DeviceRGB", &differences, 0, false),
        (b"DeviceCMYK", &ink, 0, true),
        (b"DeviceCMYK", &ink, 1, false),
    ] {
        let parameters = dictionary! { "ColorTransform" => transform };
        for parameters in [
            Object::Dictionary(parameters.clone()),
            Object::Array(vec![Object::Dictionary(parameters)]),
        ] {
            let mut doc = page_doc(
                image_stream(
                    color_space,
                    400,
                    400,
                    content.clone(),
                    Some(b"DCTDecode"),
                    dictionary! { "DecodeParms" => parameters.clone() },
                ),
                100.0,
                100.0,
            );

            let summary = optimize_images(
                &mut doc,
                &OptimizationOptions {
                    jpeg_quality: Some(60),
                    target_dpi: Some(150),
                },
            )?;

            let image = first_image_stream(&doc);
            assert_eq!(
                summary.optimized == 1,
                rewritten,
                "{transform}: {summary:?}"
            );
            assert_eq!(summary.skipped_risky == 1, !rewritten);
            assert_eq!(&image.content == content, !rewritten);
            assert_eq!(
                image.dict.get(b"DecodeParms").ok(),
                (!rewritten).then_some(&parameters)
            );
        }
    }
    Ok(())
}
