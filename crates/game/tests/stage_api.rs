//! Tests for display-layer primitives and runtime support types
//! (`pb2_game::page::stage_api`).
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "Hand-built states compared exactly as the original computes"
)]

use pb2_game::map_load::first_pass::skin_properties::SkinValue;
use pb2_game::page::stage_api::{
    AdjustColorFilter, BitmapData, BlurFilter, COLOR_SETTER_ERROR, ColorTransform,
    DisplayTransform, ImageLoader, LoaderOutcome, Matrix, MouseCursor, OnceLogger,
    PlaybackInstance, ResourceNamer, SharedObject, SoundListener, SoundTransformProxy,
    StageEventId, StorageHost, TextFormat, UNKNOWN_EVENT_ID, UrlLoaderPool, UrlRequest, WaterBlend,
    WaterFrameStyle, validate_navigate_url, water_frame_style,
};

#[derive(Default)]
struct MemoryStorage(Vec<(String, String)>);

impl StorageHost for MemoryStorage {
    fn get_item(&self, key: &str) -> Option<String> {
        self.0
            .iter()
            .find(|(stored, _)| stored == key)
            .map(|(_, value)| value.clone())
    }
    fn set_item(&mut self, key: &str, value: &str) {
        if let Some((_, kept)) = self.0.iter_mut().find(|(stored, _)| stored == key) {
            value.clone_into(kept);
        } else {
            self.0.push((key.to_owned(), value.to_owned()));
        }
    }
}

#[test]
fn once_logger_deduplicates_when_uncompiled_and_skips_when_compiled() {
    let mut logger = OnceLogger::default();
    assert!(!logger.trace_once(true, "warn"));
    assert!(logger.trace_once(false, "warn"));
    assert!(!logger.trace_once(false, "warn"));
    assert_eq!(logger.throw_once(true, "boom"), Ok(()));
    assert_eq!(logger.throw_once(false, "boom"), Err("boom".to_owned()));
    assert_eq!(logger.throw_once(false, "boom"), Ok(()));
}

#[test]
fn color_transform_and_filters_match_css_and_svg_output() {
    let mut transform = ColorTransform::new((0.5, 1.0, 0.25, 1.0), (10.0, 0.0, -5.0, 0.0), 0.0);
    assert_eq!(
        transform.set_color(f64::from(0x00ff_0000)),
        Err(COLOR_SETTER_ERROR)
    );
    let (css, svg) = transform.to_css_filter(0.0, false);
    assert_eq!(css, "url(#svg_filter)");
    assert_eq!(
        svg.as_deref(),
        Some("0.5 0 0 0 10 0 1 0 0 0 0 0 0.25 0 -5 0 0 0 1 0")
    );
    let (cached_css, cached_svg) = transform.to_css_filter(0.0, false);
    assert_eq!(cached_css, "url(#svg_filter)");
    assert!(cached_svg.is_none());

    let mut wrapper = DisplayTransform::default();
    assert!(!wrapper.use_color_transform);
    wrapper.set_color_transform(transform.duplicate(1.0));
    assert!(wrapper.use_color_transform);

    let adjust = AdjustColorFilter {
        brightness: 110.0,
        contrast: 50.0,
        saturation: -100.0,
        hue: 90.0,
    };
    assert_eq!(
        adjust.to_css_filter(),
        "contrast(1.5)brightness(2)saturate(0)hue-rotate(90deg)"
    );

    let blur = BlurFilter {
        horizontal: 8.0,
        vertical: 4.0,
    };
    assert_eq!(blur.to_css_filter(), "blur(4px)");
    assert_eq!(blur.bounds_extension(), 8.0);
}

#[test]
fn geometry_cursor_url_loader_and_events_behave_as_specified() {
    static UPDATES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let mut matrix = Matrix::default();
    matrix.translate(3.0, -4.0);
    matrix.scale(2.0, 0.5);
    assert_eq!(matrix.translate_horizontal, 3.0);
    assert_eq!(matrix.translate_vertical, -4.0);
    assert_eq!(matrix.scale_horizontal, 2.0);
    assert_eq!(matrix.scale_vertical, 0.5);
    assert_eq!(TextFormat::default().size, 30.0);

    let mut cursor = MouseCursor::default();
    assert!(cursor.hide());
    assert!(!cursor.hide());
    assert_eq!(cursor.css_cursor(false), None);
    assert_eq!(cursor.css_cursor(true), Some("none"));
    cursor.set_debug(1.0);
    assert!(!cursor.is_hidden);
    assert!(!cursor.hide());
    assert_eq!(cursor.css_cursor(true), Some(""));

    assert!(validate_navigate_url(&UrlRequest::new("https://plazmaburst2.com")).is_ok());
    assert!(validate_navigate_url(&UrlRequest::new("http://www.coolbuddy.com/game")).is_ok());
    assert_eq!(
        validate_navigate_url(&UrlRequest::new("http://evil.example")),
        Err("Incorrect URL: http://evil.example".to_owned())
    );

    let mut pool = UrlLoaderPool::default();
    let approved_url = "https://example.com/mimage_cache?approved_status_only=1";
    assert!(!pool.attempt_caching(approved_url, 200, "no"));
    assert!(pool.attempt_caching(approved_url, 200, "yes"));
    assert_eq!(pool.lookup_cache(approved_url), Some("yes"));

    let image_url = "https://example.com/mimage_cache?id=1";
    assert!(!pool.attempt_caching(image_url, 200, "too short"));
    let long_body = "x".repeat(320);
    assert!(pool.attempt_caching(image_url, 200, &long_body));
    assert_eq!(pool.lookup_cache(image_url), Some(long_body.as_str()));

    assert_eq!(StageEventId::name_of(5), "ENTER_FRAME");
    assert_eq!(StageEventId::name_of(23), "KEY_DOWN");
    assert_eq!(StageEventId::name_of(-42), UNKNOWN_EVENT_ID);

    let mut storage = MemoryStorage::default();
    let opened = SharedObject::get_local("pb2_save", &storage);
    assert!(opened.is_some());
    let Some(mut shared) = opened else {
        return;
    };
    assert_eq!(shared.data, SkinValue::Object(Vec::new()));
    shared.data = SkinValue::Object(vec![("plays".to_owned(), SkinValue::Number(2.0))]);
    shared.flush(&mut storage);
    assert_eq!(
        SharedObject::get_local("pb2_save", &storage),
        Some(shared.clone())
    );
    shared.clear();
    assert_eq!(shared.data, SkinValue::Object(Vec::new()));
    assert_eq!(
        storage.get_item("pb2_save").as_deref(),
        Some("{\"plays\":2}")
    );
    storage.set_item("pb2_save", "not json");
    assert!(SharedObject::get_local("pb2_save", &storage).is_none());

    let mut loader = ImageLoader::default();
    assert_eq!(
        loader.handle_data(&mut pool, image_url, 200, &long_body, false, true),
        LoaderOutcome::Complete
    );
    assert!(loader.has_content);
    assert_eq!(loader.bytes_loaded, loader.bytes_total);
    let mut bad_loader = ImageLoader::default();
    assert_eq!(
        bad_loader.handle_data(&mut pool, image_url, 200, "bad", false, false),
        LoaderOutcome::IoError
    );
    assert!(!bad_loader.has_content);

    assert_eq!(
        water_frame_style(1.0),
        Some(WaterFrameStyle {
            color: "#91fa0c",
            blend: WaterBlend::Overlay,
        })
    );
    assert_eq!(
        water_frame_style(2.0),
        Some(WaterFrameStyle {
            color: "#CBE6EE",
            blend: WaterBlend::Multiply,
        })
    );
    assert!(water_frame_style(4.0).is_none());

    let mut proxy = SoundTransformProxy::new(0.5);
    let update = |transform: &pb2_game::gravitator_sound::SoundTransform| {
        assert_eq!(transform.volume, 0.8);
        UPDATES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    };
    let first = SoundListener::new(update);
    proxy.subscribe(first.clone());
    proxy.subscribe(first.clone());
    proxy.subscribe(SoundListener::new(update));
    proxy.set_volume(0.8);
    proxy.set_left_to_left(0.25);
    assert_eq!(UPDATES.load(std::sync::atomic::Ordering::Relaxed), 4);
    proxy.unsubscribe(&first);
    proxy.set_volume(0.8);
    let mut cloned = proxy.duplicate();
    cloned.set_volume(0.8);
    assert_eq!(UPDATES.load(std::sync::atomic::Ordering::Relaxed), 5);
    assert_eq!(cloned.inner.volume, 0.8);
    assert_eq!(cloned.inner.left_to_left, 0.25);
    let mut playback = PlaybackInstance::new(&proxy);
    playback.add_event_listener(3, 12);
    playback.add_event_listener(3, 16);
    playback.stop();
    assert_eq!(playback.callbacks, vec![(3, 16)]);

    let mut bitmap = BitmapData::missing_image();
    assert_eq!(bitmap.width, 2);
    assert_eq!(bitmap.height, 2);
    let fade = ColorTransform::new((1.0, 1.0, 1.0, 0.5), (0.0, 0.0, 0.0, 10.0), 0.0);
    bitmap.apply_color_transform(&fade);
    assert_eq!(bitmap.pixels.get(3).copied(), Some(61));
    bitmap.dispose();
    assert!(!bitmap.is_live);

    let mut namer = ResourceNamer::default();
    let mut context = None;
    assert_eq!(namer.next_name(&mut context), "[ resource 0 ]");
    assert_eq!(namer.next_name(&mut None), "[ resource 1 ]");
    assert_eq!(namer.next_name(&mut context), "[ resource 0 ]");
    assert_eq!(namer.next_id, 2);
}

#[test]
fn text_field_parses_html_colors_stickers_entities_and_font_line_height() {
    use pb2_game::page::text_field::{
        DEFAULT_FALLBACK_COLOR, HtmlPart, TextField, as_hex_color, is_six_digit_hex_code,
    };

    assert!(is_six_digit_hex_code("#78DBE2"));
    assert!(!is_six_digit_hex_code("#12345"));
    assert_eq!(as_hex_color("#a1b2c3", DEFAULT_FALLBACK_COLOR), "#a1b2c3");
    assert_eq!(as_hex_color("red", DEFAULT_FALLBACK_COLOR), "#000000");

    let mut field = TextField::default();
    field.set_font("bold 12px Arial");
    assert_eq!(field.line_height.to_bits(), (12.0_f64 * 1.2).to_bits());
    assert!(field.set_html_text(
        "<font color=\"#FF0000\">&lt;Bob&gt;</font>: hi /s11\n<font color=\"#00FF00\">ok</font>"
    ));
    assert_eq!(
        field.parts,
        Some(vec![
            HtmlPart::Text {
                line: 0,
                text: "<Bob>".to_owned(),
                color: Some("#FF0000".to_owned()),
            },
            HtmlPart::Text {
                line: 0,
                text: ": hi ".to_owned(),
                color: None,
            },
            HtmlPart::Sticker(11),
            HtmlPart::Text {
                line: 0,
                text: String::new(),
                color: None,
            },
            HtmlPart::Text {
                line: 1,
                text: "ok".to_owned(),
                color: Some("#00FF00".to_owned()),
            },
            HtmlPart::Text {
                line: 1,
                text: String::new(),
                color: None,
            },
        ])
    );
}

#[derive(Default)]
struct TextCanvas {
    runs: Vec<(String, String, (f64, f64))>,
    children: Vec<(f64, f64)>,
    filter_count: usize,
    smoothing_count: usize,
}

impl pb2_game::page::text_field::TextGraphics for TextCanvas {
    fn clear_or_create(&mut self) {
        self.runs.clear();
    }
    fn remove_last_sticker(&mut self) -> bool {
        self.children.pop().is_some()
    }
    fn has_filters(&self) -> bool {
        true
    }
    fn set_merged_filter(&mut self) {
        self.filter_count += 1;
    }
    fn write_text(&mut self, run: pb2_game::page::text_field::TextRun<'_>) -> f64 {
        self.runs
            .push((run.text.to_owned(), run.color.to_owned(), run.position));
        7.0
    }
    fn add_sticker(&mut self, scale: (f64, f64), frame: usize) -> (f64, f64) {
        assert_eq!(scale, (0.5, 0.25));
        assert_eq!(frame, 1);
        (3.0, 13.0)
    }
    fn position_sticker(&mut self, top: f64, left: f64) {
        self.children.push((top, left));
    }
    fn antialias(&mut self) {
        self.smoothing_count += 1;
    }
}

#[test]
fn redraw_measures_runs_and_removes_previous_stickers() {
    let mut field = pb2_game::page::text_field::TextField {
        use_flash_custom_antialias: true,
        ..Default::default()
    };
    field.set_font("10px serif");
    field.set_html_text("A/s1<font color='#123456'>B</font>\nC");
    let mut canvas = TextCanvas::default();
    field.update_graphics(&mut canvas, (2.0, 4.0));
    assert_eq!(canvas.children, vec![(-11.0, 7.0)]);
    assert_eq!(
        canvas.runs.get(1),
        Some(&("B".into(), "#123456".into(), (19.0, 0.0)))
    );
    assert_eq!(
        canvas.runs.last(),
        Some(&("C".into(), "#ffffff".into(), (0.0, 12.0)))
    );
    field.set_text("");
    field.update_graphics(&mut canvas, (2.0, 4.0));
    assert!(canvas.children.is_empty());
    assert_eq!(canvas.runs.len(), 1);
    assert_eq!(canvas.filter_count, 1);
    assert_eq!(canvas.smoothing_count, 2);
}

#[derive(Default)]
struct ListenerLog(Vec<(u64, Option<String>)>);

impl pb2_game::page::url_loader::ListenerHost for ListenerLog {
    fn invoke(
        &mut self,
        identity: u64,
        loader: &mut pb2_game::page::url_loader::UrlLoader,
        error: Option<&str>,
    ) {
        self.0.push((identity, error.map(String::from)));
        if identity == 1 {
            loader.remove_event_listener(StageEventId::Complete, 1);
        }
    }
}

#[test]
fn text_loads_check_the_group_before_retrying_and_dispatch_the_live_list() {
    use pb2_game::page::url_loader::{ABORT_MESSAGE, Listener, LoadTask, UrlLoader};
    let mut loader = UrlLoader::default();
    let mut host = ListenerLog::default();
    let mut pool = UrlLoaderPool {
        active_loads: 15,
        ..UrlLoaderPool::default()
    };
    let mut request = UrlRequest::new("https://example.test/mimage_cache?approved_status_only");
    request.method = "PoSt".to_owned();
    request.data.push(("label".into(), "a + 🍏".into()));
    let listener = |identity| Listener {
        identity,
        source: String::from("same body"),
    };
    loader.add_event_listener(StageEventId::IoError, listener(4), false);
    for index in [1, 2, 2, 3] {
        loader.add_event_listener(StageEventId::Complete, listener(index), false);
    }
    assert!(
        loader
            .add_event_listener(StageEventId::Complete, listener(5), true)
            .duplicate_source
    );
    assert_eq!(
        loader.load(&mut pool, &request, &mut host),
        LoadTask::Fetch {
            url: request.url.clone(),
            method: "post".into(),
            content_type: "application/x-www-form-urlencoded",
            body: Some("label=a+%2B+%F0%9F%8D%8F".into())
        }
    );
    assert_eq!(
        loader.load(&mut pool, &request, &mut host),
        LoadTask::Retry {
            group: 0,
            delay: 200.0
        }
    );
    loader.fetch_ended(&mut pool, None, &mut host);
    assert_eq!(pool.active_loads, 15);
    assert!(host.0.is_empty());
    loader.handle_data(&mut pool, &request.url, Some(200), "yes".into(), &mut host);
    assert_eq!(host.0, vec![(1, None), (3, None)]);
    pool.give_up_on_previous_load_group();
    assert_eq!(
        loader.retry(&mut pool, &request, 0, &mut host),
        LoadTask::Complete
    );
    assert_eq!(host.0.last(), Some(&(4, Some(ABORT_MESSAGE.into()))));
    host.0.clear();
    pool.active_loads = 16;
    assert_eq!(
        loader.load(&mut pool, &request, &mut host),
        LoadTask::Complete
    );
    assert_eq!(pool.active_loads, 16);
    assert_eq!(host.0, vec![(2, None), (3, None)]);
    assert_eq!(loader.bytes_loaded, loader.bytes_total);
    assert_eq!(loader.data.as_deref(), Some("yes"));
}
