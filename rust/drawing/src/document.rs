//! A picture and everything drawn on it, still apart, so the drawings can be changed later. The file is a zip, the same
//! as the C# app makes. What was blacked out is never in it: that becomes part of the picture first.

use crate::drawing::{Drawing, Kind, Text, TextBox};
use crate::surface::Surface;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use serde_json::{json, Map, Number, Value};
use std::io::{Cursor, Read, Seek, Write};
use std::sync::Arc;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const INDEX: &str = "drawing.json";
const PICTURE: &str = "picture.png";
const BACKDROP: &str = "before-background.png";
const ORIGINAL: &str = "original";

/// Anything beyond these comes from a damaged file, and would take all the memory to draw.
const FURTHEST: u32 = 1_000_000;
const LARGEST: f32 = 20_000.0;

/// Pixels are not multiplied by their alpha, and see-through ones keep their color.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub image: Image,
    /// Pixels per meter across and down, if the file says so. The C# app draws text by it.
    pub per_meter: Option<(u32, u32)>,
}

/// A picture before its background was added, and where it went.
#[derive(Clone, Debug, PartialEq)]
pub struct Backdrop {
    pub picture: Arc<Picture>,
    /// The settings of the background, as they are in the file.
    pub look: Value,
    pub placement: Rect,
    /// How large the picture is with the background.
    pub whole: (i32, i32),
}

impl Backdrop {
    /// Where the picture without the background is, when all of it is shown in an area.
    pub fn shown_in(&self, area: Rect) -> Rect {
        let (x, y) = (area.w as f32 / self.whole.0.max(1) as f32, area.h as f32 / self.whole.1.max(1) as f32);
        let part = |start: i32, at: i32, scale: f32| (start as f32 + at as f32 * scale).round_ties_even() as i32;
        let size = |size: i32, scale: f32| (size as f32 * scale).round_ties_even() as i32;
        let place = self.placement;
        Rect::new(part(area.x, place.x, x), part(area.y, place.y, y), size(place.w, x), size(place.h, y))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub picture: Picture,
    pub drawings: Vec<Arc<Drawing>>,
    /// Where the picture was on the canvas the drawings were made on. Their positions refer to it.
    pub shown: Rect,
    /// How many pixels of the picture one of that canvas was, both ways: `shown` is in whole pixels, and for a long and
    /// narrow picture that says it wrong. The C# app does not say it, and stretched each side by itself.
    pub scale: Option<f32>,
    pub next_step: i32,
    pub backdrop: Option<Backdrop>,
    /// The file as it was before it was first replaced, and its ending with the dot. Leave it out once something was
    /// blacked out.
    pub original: Option<(Vec<u8>, String)>,
    /// The file it belongs to. Only for cleaning up.
    pub saved_as: Option<String>,
    /// What a newer version saved with it.
    pub other: Map<String, Value>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Broken(pub String);

impl std::fmt::Display for Broken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "The drawing cannot be read: {}", self.0)
    }
}

impl std::error::Error for Broken {}

impl From<zip::result::ZipError> for Broken {
    fn from(error: zip::result::ZipError) -> Self {
        Self(error.to_string())
    }
}

impl From<std::io::Error> for Broken {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

fn wrong(what: &str) -> Broken {
    Broken(format!("{what} is missing or wrong"))
}

impl Document {
    pub fn new(picture: Image, drawings: Vec<Arc<Drawing>>) -> Self {
        Self {
            shown: Rect::new(0, 0, picture.width, picture.height),
            scale: None,
            picture: Picture { image: picture, per_meter: None },
            drawings,
            next_step: 1,
            backdrop: None,
            original: None,
            saved_as: None,
            other: Map::new(),
        }
    }

    pub(crate) fn larger(&self) -> (f32, f32) {
        larger(&self.picture.image, self.shown, self.scale)
    }

    /// The same on a background. `whole` is the picture with it, and `placement` is where the picture went.
    pub fn on_backdrop(self, look: Value, whole: Image, placement: Rect) -> Self {
        let (x, y) = self.larger();
        let scaled = |size: i32, by: f32| (size as f32 / by).round_ties_even() as i32;
        let shown = Rect::new(self.shown.x - scaled(placement.x, x), self.shown.y - scaled(placement.y, y), scaled(whole.width, x), scaled(whole.height, y));
        let size = (whole.width, whole.height);
        let per_meter = self.picture.per_meter;
        Self {
            backdrop: Some(Backdrop { picture: Arc::new(self.picture), look, placement, whole: size }),
            picture: Picture { image: whole, per_meter },
            shown,
            ..self
        }
    }

    pub fn write(&self, to: impl Write + Seek) -> Result<(), Broken> {
        let mut file = ZipWriter::new(to);
        // Pictures are packed already.
        let plain = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let mut add = |name: &str, bytes: &[u8], how: SimpleFileOptions| -> Result<(), Broken> {
            file.start_file(name, how.large_file(bytes.len() > 0xFFFF_0000))?;
            Ok(file.write_all(bytes)?)
        };
        add(PICTURE, &self.picture.png()?, plain)?;
        if let Some(backdrop) = &self.backdrop {
            add(BACKDROP, &backdrop.picture.png()?, plain)?;
        }
        let mut pictures: Vec<&Picture> = Vec::new();
        let drawings: Vec<Value> = self.drawings.iter().map(|drawing| to_json(drawing, &mut pictures)).collect();
        for (i, picture) in pictures.iter().enumerate() {
            add(&format!("{i}.png"), &picture.png()?, plain)?;
        }
        if let Some((original, _)) = &self.original {
            add(ORIGINAL, original, plain)?;
        }

        let mut all = self.other.clone();
        all.insert("Drawings".into(), drawings.into());
        all.insert("Shown".into(), rect(self.shown));
        if let Some(scale) = self.scale {
            all.insert("PictureScale".into(), scale.into());
        }
        all.insert("NextStepNumber".into(), self.next_step.into());
        all.insert("Look".into(), self.backdrop.as_ref().map_or(Value::Null, |backdrop| backdrop.look.clone()));
        all.insert("Placement".into(), rect(self.backdrop.as_ref().map_or(Rect::EMPTY, |backdrop| backdrop.placement)));
        all.insert("OriginalExtension".into(), self.original.as_ref().map_or(Value::Null, |(_, ending)| ending.clone().into()));
        all.insert("SavedAs".into(), self.saved_as.clone().map_or(Value::Null, Value::from));
        add(INDEX, Value::from(all).to_string().as_bytes(), SimpleFileOptions::default().compression_method(CompressionMethod::Deflated))?;
        file.finish()?;
        Ok(())
    }

    /// The file with something else in its index. For tests of damaged ones.
    #[doc(hidden)]
    pub fn with_index(&self, change: &mut dyn FnMut(&mut Value)) -> Vec<u8> {
        let mut whole = Cursor::new(Vec::new());
        self.write(&mut whole).expect("it can be written");
        let mut from = ZipArchive::new(whole).expect("it can be read");
        let mut to = ZipWriter::new(Cursor::new(Vec::new()));
        for name in from.file_names().map(str::to_owned).collect::<Vec<_>>() {
            let mut bytes = entry(&mut from, &name).ok().flatten().unwrap_or_default();
            if name == INDEX {
                let mut all = serde_json::from_slice(&bytes).expect("it is JSON");
                change(&mut all);
                bytes = all.to_string().into_bytes();
            }
            to.start_file(name, SimpleFileOptions::default()).and_then(|()| Ok(to.write_all(&bytes)?)).expect("it can be written");
        }
        to.finish().expect("it can be written").into_inner()
    }

    pub fn read(from: impl Read + Seek) -> Result<Self, Broken> {
        let mut file = ZipArchive::new(from)?;
        let mut pictures = Vec::new();
        while let Some(bytes) = entry(&mut file, &format!("{}.png", pictures.len()))? {
            pictures.push(Arc::new(Picture::from_png(&bytes)?));
        }
        let mut all = index(&mut file)?;
        let picture = Picture::from_png(&entry(&mut file, PICTURE)?.ok_or_else(|| wrong("The picture"))?)?;
        let Some(Value::Array(drawings)) = all.remove("Drawings") else { return Err(wrong("Drawings")) };
        let drawings = drawings.into_iter().map(|drawing| from_json(drawing, &pictures).map(Arc::new)).collect::<Result<_, _>>()?;

        let mut fields = Fields(all);
        let (shown, next_step, placement) = (fields.rect("Shown")?, fields.whole("NextStepNumber", 1)?.max(1), fields.rect("Placement")?);
        let (ending, saved_as) = (fields.maybe_text("OriginalExtension")?, fields.maybe_text("SavedAs")?);
        let scale = Some(fields.size("PictureScale", 0.0)?).filter(|scale| *scale > 0.0);
        let look = fields.0.remove("Look").filter(|look| !look.is_null());
        let before = entry(&mut file, BACKDROP)?;
        let backdrop = match (look, before) {
            (Some(look), Some(before)) => {
                Some(Backdrop { picture: Arc::new(Picture::from_png(&before)?), look, placement, whole: (picture.image.width, picture.image.height) })
            }
            _ => None,
        };
        let original = match ending {
            Some(ending) => entry(&mut file, ORIGINAL)?.map(|original| (original, ending)),
            None => None,
        };
        Ok(Self { picture, drawings, shown, scale, next_step, backdrop, original, saved_as, other: fields.0 })
    }

    /// The file a document was saved for, without reading the rest.
    pub fn read_saved_as(from: impl Read + Seek) -> Result<Option<String>, Broken> {
        Fields(index(&mut ZipArchive::new(from)?)?).maybe_text("SavedAs")
    }
}

fn entry(file: &mut ZipArchive<impl Read + Seek>, name: &str) -> Result<Option<Vec<u8>>, Broken> {
    let mut entry = match file.by_name(name) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

fn index(file: &mut ZipArchive<impl Read + Seek>) -> Result<Map<String, Value>, Broken> {
    let bytes = entry(file, INDEX)?.ok_or_else(|| wrong(INDEX))?;
    // .NET may write a mark in front that says it is UTF-8.
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    serde_json::from_slice(bytes).map_err(|error| Broken(error.to_string()))
}

impl Picture {
    pub fn png(&self) -> Result<Vec<u8>, Broken> {
        let bad = |error: png::EncodingError| Broken(error.to_string());
        let bytes: Vec<u8> = self.image.pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8]).collect();
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, self.image.width as u32, self.image.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_compression(png::Compression::Fast);
        encoder.set_pixel_dims(self.per_meter.map(|(xppu, yppu)| png::PixelDimensions { xppu, yppu, unit: png::Unit::Meter }));
        let mut writer = encoder.write_header().map_err(bad)?;
        writer.write_image_data(&bytes).map_err(bad)?;
        writer.finish().map_err(bad)?;
        Ok(file)
    }

    pub fn from_png(bytes: &[u8]) -> Result<Self, Broken> {
        let bad = |error: png::DecodingError| Broken(error.to_string());
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(bad)?;
        let mut bytes = vec![0; reader.output_buffer_size().ok_or_else(|| wrong("The size of a picture"))?];
        let info = reader.next_frame(&mut bytes).map_err(bad)?;
        let argb = |a: u8, r: u8, g: u8, b: u8| u32::from_be_bytes([a, r, g, b]);
        let bytes = &bytes[..info.buffer_size()];
        let pixels = match info.color_type {
            png::ColorType::Rgba => bytes.chunks_exact(4).map(|p| argb(p[3], p[0], p[1], p[2])).collect(),
            png::ColorType::Rgb => bytes.chunks_exact(3).map(|p| argb(255, p[0], p[1], p[2])).collect(),
            png::ColorType::GrayscaleAlpha => bytes.chunks_exact(2).map(|p| argb(p[1], p[0], p[0], p[0])).collect(),
            png::ColorType::Grayscale => bytes.iter().map(|p| argb(255, *p, *p, *p)).collect(),
            png::ColorType::Indexed => return Err(wrong("The kind of a picture")),
        };
        let per_meter = reader.info().pixel_dims.filter(|dims| dims.unit == png::Unit::Meter).map(|dims| (dims.xppu, dims.yppu));
        let size = |edge: u32| i32::try_from(edge).map_err(|_| wrong("The size of a picture"));
        Ok(Self { image: Image { pixels, width: size(info.width)?, height: size(info.height)? }, per_meter })
    }
}

/// How much larger the picture is than where it was shown, sideways and down.
fn larger(picture: &Image, shown: Rect, scale: Option<f32>) -> (f32, f32) {
    let side = |real: i32, shown: i32| real as f32 / shown.max(1) as f32;
    scale.map_or_else(|| (side(picture.width, shown.w), side(picture.height, shown.h)), |scale| (scale, scale))
}

/// Makes blacked out areas part of the picture.
///
/// `shown` is where the picture was when the drawings were made on it, and `scale` as in a `Document`. `left` says what is
/// left of a drawing that these areas were put on. Returns the picture and the other drawings.
pub(crate) fn bake(picture: &Image, shown: Rect, scale: Option<f32>, drawings: &[Arc<Drawing>], mut left: impl FnMut(&Arc<Drawing>, &[Rect]) -> Option<Arc<Drawing>>) -> (Image, Vec<Arc<Drawing>>) {
    let mut picture = picture.clone();
    let all = Rect::new(0, 0, picture.width, picture.height);
    let (x, y) = larger(&picture, shown, scale);
    let mut to = Surface::new(&mut picture, all);
    let black = |drawing: &Arc<Drawing>| if let Kind::Blackout(area) = drawing.kind { Some(area) } else { None };
    for area in drawings.iter().filter_map(black).filter(|area| !area.is_empty()) {
        // Every pixel it touches. 100.00001 is still pixel 100.
        let start = |at: i32, from: i32, scale: f32| ((at - from) as f32 * scale + 0.001).floor() as i32;
        let end = |at: i32, from: i32, scale: f32| ((at - from) as f32 * scale - 0.001).ceil() as i32;
        let area = Rect::edges(start(area.x, shown.x, x), start(area.y, shown.y, y), end(area.right(), shown.x, x), end(area.bottom(), shown.y, y));
        to.set(area, |_, _| Some(0xFF00_0000));
    }
    let others = drawings
        .iter()
        .enumerate()
        .filter_map(|(i, drawing)| match drawing.kind {
            Kind::Blackout(_) => None,
            Kind::Unknown(_) => Some(drawing.clone()),
            _ => {
                let over: Vec<Rect> = drawings[i + 1..].iter().filter_map(black).collect();
                if over.is_empty() { Some(drawing.clone()) } else { left(drawing, &over) }
            }
        })
        .collect();
    (picture, others)
}

fn place(p: Point) -> Value {
    json!([p.x, p.y])
}

fn places(points: &[Point]) -> Value {
    points.iter().map(|p| place(*p)).collect::<Vec<_>>().into()
}

fn rect(area: Rect) -> Value {
    json!([area.x, area.y, area.w, area.h])
}

/// As a whole number, like .NET.
fn color(color: Color) -> Value {
    i32::from_be_bytes([color.a, color.r, color.g, color.b]).into()
}

/// Without the digits that only come from having more room.
fn float(value: f32) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e9 {
        return (value as i64).into();
    }
    value.to_string().parse().ok().and_then(Number::from_f64).map_or(0.into(), Value::Number)
}

fn to_json<'a>(drawing: &'a Drawing, pictures: &mut Vec<&'a Picture>) -> Value {
    if let Kind::Unknown(_) = drawing.kind {
        return drawing.other.clone().into();
    }
    let (name, fields) = match &drawing.kind {
        Kind::Pen { points, color: c, exact } => ("drawstroke", json!({ "Points": places(points), "Color": color(*c), "PreservePoints": exact })),
        Kind::Blur(area) => ("blurrect", json!({ "Rect": rect(*area) })),
        Kind::Blackout(area) => ("blackoutrect", json!({ "Rect": rect(*area) })),
        Kind::Spotlight(area) => ("spotlight", json!({ "Rect": rect(*area) })),
        Kind::Image { rect: area, picture, opacity } => {
            pictures.push(picture);
            ("image", json!({ "Rect": rect(*area), "Picture": pictures.len() - 1, "Opacity": float(*opacity) }))
        }
        Kind::Arrow { from, to, color: c } => ("arrow", json!({ "From": place(*from), "To": place(*to), "Color": color(*c) })),
        Kind::CurvedArrow { points, color: c } => ("curvedarrow", json!({ "Points": places(points), "Color": color(*c) })),
        Kind::Highlight { rect: area, color: c } => ("highlight", json!({ "Rect": rect(*area), "Color": color(*c) })),
        Kind::Step { at, number, color: c } => ("stepnumber", json!({ "Pos": place(*at), "Number": number, "Color": color(*c) })),
        Kind::Eraser { rect: area, color: c } => ("eraserfill", json!({ "Rect": rect(*area), "Color": color(*c) })),
        Kind::Text(text) => (
            "text",
            json!({
                "Pos": place(text.at), "Text": text.text, "FontSize": float(text.size), "Color": color(text.color), "Bold": text.bold, "Italic": text.italic,
                "Stroke": text.outline, "Shadow": text.shadow, "Background": text.background, "FontFamily": text.family,
                "StrokeWidth": float(text.outline_width),
                "BackgroundStyle": match text.text_box { TextBox::Fill => 0, TextBox::Dark => 1, TextBox::Light => 2, TextBox::Other(number) => number },
            }),
        ),
        Kind::Magnifier { at, source } => ("magnifier", json!({ "Pos": place(*at), "SrcRect": rect(*source) })),
        Kind::Emoji { at, emoji, size } => ("emoji", json!({ "Pos": place(*at), "Emoji": emoji, "Size": float(*size) })),
        Kind::Line { from, to, color: c } => ("line", json!({ "From": place(*from), "To": place(*to), "Color": color(*c) })),
        Kind::Ruler { from, to } => ("ruler", json!({ "From": place(*from), "To": place(*to) })),
        Kind::Rectangle { rect: area, color: c, filled } => ("rectshape", json!({ "Rect": rect(*area), "Color": color(*c), "Filled": filled })),
        Kind::Circle { rect: area, color: c, filled } => ("circleshape", json!({ "Rect": rect(*area), "Color": color(*c), "Filled": filled })),
        Kind::Unknown(name) => (name.as_str(), json!({})),
    };
    let mut all = Map::new();
    // .NET only finds it in front.
    all.insert("$type".into(), name.into());
    all.extend(drawing.other.clone());
    if let Value::Object(fields) = fields {
        all.extend(fields);
    }
    all.insert("Weight".into(), float(drawing.weight));
    all.insert("Scale".into(), float(drawing.scale));
    all.insert("HandDrawn".into(), drawing.hand_drawn.into());
    all.insert("Seed".into(), drawing.seed.into());
    all.insert("Rotation".into(), float(drawing.rotation));
    all.into()
}

/// What is taken out of here is known. The rest is kept for a newer version.
struct Fields(Map<String, Value>);

impl Fields {
    fn take<T>(&mut self, name: &str, missing: T, read: impl FnOnce(&Value) -> Option<T>) -> Result<T, Broken> {
        self.0.remove(name).map_or(Ok(missing), |value| read(&value).ok_or_else(|| wrong(name)))
    }

    /// Places and sizes in pixels. No picture is this large, so a drawing further away is not one that anybody made.
    fn numbers<const N: usize>(value: &Value) -> Option<[i32; N]> {
        let numbers: Vec<i32> = value.as_array()?.iter().map(|value| whole(value).filter(|number| number.unsigned_abs() <= FURTHEST)).collect::<Option<_>>()?;
        numbers.try_into().ok()
    }

    fn rect(&mut self, name: &str) -> Result<Rect, Broken> {
        self.take(name, Rect::EMPTY, |value| Self::numbers(value).map(|[x, y, w, h]| Rect { x, y, w, h }))
    }

    fn point(&mut self, name: &str) -> Result<Point, Broken> {
        self.take(name, Point::default(), |value| Self::numbers(value).map(|[x, y]| Point { x, y }))
    }

    fn points(&mut self) -> Result<Vec<Point>, Broken> {
        self.take("Points", Vec::new(), |value| value.as_array()?.iter().map(|p| Self::numbers(p).map(|[x, y]| Point { x, y })).collect())
    }

    fn whole(&mut self, name: &str, missing: i32) -> Result<i32, Broken> {
        self.take(name, missing, whole)
    }

    fn color(&mut self) -> Result<Color, Broken> {
        let [a, r, g, b] = self.whole("Color", 0)?.to_be_bytes();
        Ok(Color { a, r, g, b })
    }

    fn float(&mut self, name: &str, missing: f32) -> Result<f32, Broken> {
        self.take(name, missing, |value| value.as_f64().map(|value| value as f32).filter(|value| value.is_finite()))
    }

    /// A size, which is not less than nothing.
    fn size(&mut self, name: &str, missing: f32) -> Result<f32, Broken> {
        let size = self.float(name, missing)?;
        if (0.0..=LARGEST).contains(&size) { Ok(size) } else { Err(wrong(name)) }
    }

    fn yes(&mut self, name: &str) -> Result<bool, Broken> {
        self.take(name, false, Value::as_bool)
    }

    fn maybe_text(&mut self, name: &str) -> Result<Option<String>, Broken> {
        self.take(name, None, |value| if value.is_null() { Some(None) } else { value.as_str().map(|text| Some(text.to_owned())) })
    }

    fn text(&mut self, name: &str) -> Result<String, Broken> {
        Ok(self.maybe_text(name)?.unwrap_or_default())
    }
}

fn whole(value: &Value) -> Option<i32> {
    value.as_i64()?.try_into().ok()
}

fn from_json(value: Value, pictures: &[Arc<Picture>]) -> Result<Drawing, Broken> {
    let Value::Object(all) = value else { return Err(wrong("A drawing")) };
    let Some(name) = all.get("$type").and_then(Value::as_str).map(str::to_owned) else { return Err(wrong("$type")) };
    let mut f = Fields(all);
    let kind = match name.as_str() {
        "drawstroke" => Kind::Pen { points: f.points()?, color: f.color()?, exact: f.yes("PreservePoints")? },
        "blurrect" => Kind::Blur(f.rect("Rect")?),
        "blackoutrect" => Kind::Blackout(f.rect("Rect")?),
        "spotlight" => Kind::Spotlight(f.rect("Rect")?),
        "image" => {
            let number = f.whole("Picture", -1)?;
            let picture = usize::try_from(number).ok().and_then(|number| pictures.get(number)).ok_or_else(|| wrong("Picture"))?;
            Kind::Image { rect: f.rect("Rect")?, picture: picture.clone(), opacity: f.float("Opacity", 1.0)? }
        }
        "arrow" => Kind::Arrow { from: f.point("From")?, to: f.point("To")?, color: f.color()? },
        "curvedarrow" => Kind::CurvedArrow { points: f.points()?, color: f.color()? },
        "highlight" => Kind::Highlight { rect: f.rect("Rect")?, color: f.color()? },
        "stepnumber" => Kind::Step { at: f.point("Pos")?, number: f.whole("Number", 0)?, color: f.color()? },
        "eraserfill" => Kind::Eraser { rect: f.rect("Rect")?, color: f.color()? },
        "text" => Kind::Text(Text {
            at: f.point("Pos")?,
            text: f.text("Text")?,
            size: f.size("FontSize", 0.0)?,
            color: f.color()?,
            bold: f.yes("Bold")?,
            italic: f.yes("Italic")?,
            outline: f.yes("Stroke")?,
            shadow: f.yes("Shadow")?,
            background: f.yes("Background")?,
            family: f.text("FontFamily")?,
            outline_width: f.size("StrokeWidth", 2.0)?,
            text_box: match f.whole("BackgroundStyle", 0)? {
                0 => TextBox::Fill,
                1 => TextBox::Dark,
                2 => TextBox::Light,
                other => TextBox::Other(other),
            },
        }),
        "magnifier" => Kind::Magnifier { at: f.point("Pos")?, source: f.rect("SrcRect")? },
        "emoji" => Kind::Emoji { at: f.point("Pos")?, emoji: f.text("Emoji")?, size: f.size("Size", 0.0)? },
        "line" => Kind::Line { from: f.point("From")?, to: f.point("To")?, color: f.color()? },
        "ruler" => Kind::Ruler { from: f.point("From")?, to: f.point("To")? },
        "rectshape" => Kind::Rectangle { rect: f.rect("Rect")?, color: f.color()?, filled: f.yes("Filled")? },
        "circleshape" => Kind::Circle { rect: f.rect("Rect")?, color: f.color()?, filled: f.yes("Filled")? },
        _ => return Ok(Drawing { other: f.0, ..Kind::Unknown(name).into() }),
    };
    f.0.remove("$type");
    Ok(Drawing {
        kind,
        weight: f.size("Weight", 1.0)?,
        scale: f.size("Scale", 1.0)?,
        hand_drawn: f.yes("HandDrawn")?,
        seed: f.whole("Seed", 0)?,
        rotation: f.float("Rotation", 0.0)?,
        other: f.0,
    })
}
