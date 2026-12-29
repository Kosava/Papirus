use super::*;
use i_slint_backend_testing::{TestingBackend, TestingBackendOptions};
use slint::platform::{Key, WindowEvent};

#[test]
fn sidebar_and_reader_shortcuts() {
    slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
        renderer_name: Some("software".into()),
        ..Default::default()
    })))
    .unwrap();
    let ui = AppWindow::new().unwrap();
    let requests = Rc::new(RefCell::new(vec![]));
    let capture = requests.clone();
    ui.on_thumbnail_window(move |y, h| capture.borrow_mut().push((y, h)));
    let commands = Rc::new(RefCell::new(Vec::new()));
    let capture = commands.clone();
    ui.on_command(move |s| capture.borrow_mut().push(s.to_string()));
    ui.set_has_doc(true);
    ui.set_page_count(20);
    ui.set_thumbnails(ModelRc::from(Rc::new(VecModel::from(vec![
        Image::default();
        20
    ]))));
    ui.set_show_thumbs(true);
    ui.show().unwrap();
    ui.window().set_size(slint::PhysicalSize::new(1200, 800));
    ui.window()
        .dispatch_event(WindowEvent::WindowActiveChanged(true));
    let before = ui.window().take_snapshot().unwrap();
    ui.set_sidebar_visible(true);
    let after = ui.window().take_snapshot().unwrap();
    assert!(before.as_bytes() != after.as_bytes());
    assert!(requests.borrow().iter().any(|(_, h)| *h > 164.));
    let key = |text: SharedString, down: bool| {
        ui.window().dispatch_event(if down {
            WindowEvent::KeyPressed { text }
        } else {
            WindowEvent::KeyReleased { text }
        })
    };
    key(Key::Control.into(), true);
    key("i".into(), true);
    key("i".into(), false);
    key(Key::Shift.into(), true);
    key("T".into(), true);
    key("T".into(), false);
    key(Key::Shift.into(), false);
    key(Key::Control.into(), false);
    assert_eq!(*commands.borrow(), ["invert", "reopen-tab"]);
    let position = slint::LogicalPosition::new(500., 240.);
    let button = slint::platform::PointerEventButton::Right;
    ui.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    let plain = ui.window().take_snapshot().unwrap();
    ui.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    let menu = ui.window().take_snapshot().unwrap();
    assert!(plain.as_bytes() != menu.as_bytes(), "context menu missing");
    ui.hide().unwrap();
}

#[test]
fn compact_toolbar_and_dialogs() {
    slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
        renderer_name: Some("software".into()),
        ..Default::default()
    })))
    .unwrap();
    let ui = AppWindow::new().unwrap();
    ui.set_version(env!("CARGO_PKG_VERSION").into());
    ui.show().unwrap();
    ui.window().set_size(slint::PhysicalSize::new(640, 360));
    ui.window()
        .dispatch_event(WindowEvent::WindowActiveChanged(true));
    slint::platform::update_timers_and_animations();
    let base = ui.window().take_snapshot().unwrap();
    assert_eq!(base.width(), 640);
    for (key, dialog) in [(Key::F1, 2), (Key::Escape, 0)] {
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        ui.window()
            .dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        assert_eq!(ui.get_dialog(), dialog);
        if dialog == 2 {
            let about = ui.window().take_snapshot().unwrap();
            assert!(about.as_bytes() != base.as_bytes());
        }
    }
    ui.set_dialog(1);
    let settings = ui.window().take_snapshot().unwrap();
    assert!(settings.as_bytes() != base.as_bytes());
    ui.hide().unwrap();
}

#[test]
fn drag_tab_open_result_and_control_slides() {
    slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
        renderer_name: Some("software".into()),
        ..Default::default()
    })))
    .unwrap();
    let ui = AppWindow::new().unwrap();
    ui.set_has_doc(true);
    ui.set_tabs(ModelRc::from(Rc::new(VecModel::from(
        (0..3)
            .map(|i| TabItem {
                title: format!("Dokument {}", i + 1).into(),
                active: i == 0,
            })
            .collect::<Vec<_>>(),
    ))));
    ui.set_results(ModelRc::from(Rc::new(VecModel::from(vec![SearchRow {
        page: 7,
        first: 3,
        count: 2,
    }]))));
    ui.set_sidebar_visible(true);
    ui.set_show_results(true);
    ui.set_search_info("4/5".into());
    let moved = Rc::new(std::cell::Cell::new(None));
    let track = moved.clone();
    ui.on_tab_moved(move |a, b| track.set(Some((a, b))));
    let hit = Rc::new(std::cell::Cell::new(None));
    let track = hit.clone();
    ui.on_result_clicked(move |i| track.set(Some(i)));
    let commands = Rc::new(RefCell::new(vec![]));
    let capture = commands.clone();
    ui.on_command(move |s| capture.borrow_mut().push(s.to_string()));
    ui.show().unwrap();
    ui.window().set_size(slint::PhysicalSize::new(1000, 600));
    ui.window()
        .dispatch_event(WindowEvent::WindowActiveChanged(true));
    slint::platform::update_timers_and_animations();
    ui.window().take_snapshot().unwrap();
    let drag = |x, y, end| {
        let button = slint::platform::PointerEventButton::Left;
        let position = slint::LogicalPosition::new(x, y);
        ui.window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        ui.window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        let position = slint::LogicalPosition::new(end, y);
        ui.window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        ui.window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
    };
    drag(50., 54., 423.);
    assert_eq!(moved.get(), Some((0, 2)));
    drag(80., 158., 80.);
    assert_eq!(hit.get(), Some(3));
    drag(28., 88., 28.);
    assert!(!ui.get_show_results());
    assert!(ui.get_show_thumbs());
    let press = |key: Key| {
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        ui.window()
            .dispatch_event(WindowEvent::KeyReleased { text: key.into() });
    };
    press(Key::F5);
    ui.set_presenting(true);
    let mut white = SharedPixelBuffer::<Rgba8Pixel>::new(100, 100);
    white.make_mut_bytes().fill(255);
    ui.set_slide_image(Image::from_rgba8(white));
    let snapshot = ui.window().take_snapshot().unwrap();
    assert_eq!(snapshot.as_slice()[0].r, 0);
    assert_eq!(snapshot.as_slice()[300 * 1000 + 500].r, 255);
    drag(810., 300., 810.);
    press(Key::RightArrow);
    press(Key::Escape);
    assert_eq!(
        *commands.borrow(),
        ["presentation", "slide-next", "slide-next", "slide-close"]
    );
    ui.hide().unwrap();
}

#[test]
fn annotation_dialog_and_shortcuts() {
    slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
        renderer_name: Some("software".into()),
        ..Default::default()
    })))
    .unwrap();
    let ui = AppWindow::new().unwrap();
    ui.set_has_doc(true);
    ui.set_dirty(true);
    ui.set_page_count(25);
    ui.set_current_page(2);
    ui.set_annotations(ModelRc::from(Rc::new(VecModel::from(vec![
        AnnotationItem {
            page: 2,
            index: 1,
            highlight: true,
            body: "".into(),
        },
        AnnotationItem {
            page: 3,
            index: 0,
            highlight: false,
            body: "Proveri ovaj pasus. Читање".into(),
        },
    ]))));
    let commands = Rc::new(RefCell::new(vec![]));
    let capture = commands.clone();
    ui.on_command(move |s| capture.borrow_mut().push(s.to_string()));
    ui.show().unwrap();
    ui.window().set_size(slint::PhysicalSize::new(640, 360));
    ui.window()
        .dispatch_event(WindowEvent::WindowActiveChanged(true));
    slint::platform::update_timers_and_animations();
    let key = |text: SharedString, down: bool| {
        ui.window().dispatch_event(if down {
            WindowEvent::KeyPressed { text }
        } else {
            WindowEvent::KeyReleased { text }
        })
    };
    key(Key::Control.into(), true);
    for k in ["h", "s", "j", "m"] {
        key(k.into(), true);
        key(k.into(), false);
    }
    key(Key::Control.into(), false);
    assert_eq!(
        *commands.borrow(),
        ["highlight", "save-copy", "annotations"]
    );
    assert_eq!(ui.get_dialog(), 4);
    let note = ui.window().take_snapshot().unwrap();
    let events = Rc::new(RefCell::new(Vec::new()));
    let capture = events.clone();
    ui.on_note_action(move |op, page, index, body| {
        capture
            .borrow_mut()
            .push((op.to_string(), page, index, body.to_string()))
    });
    let click = |x, y| {
        let position = slint::LogicalPosition::new(x, y);
        let button = slint::platform::PointerEventButton::Left;
        for event in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            ui.window().dispatch_event(event);
        }
    };
    click(90., 110.);
    for c in "Čaj".chars() {
        key(c.to_string().into(), true);
        key(c.to_string().into(), false);
    }
    ui.window().take_snapshot().unwrap();
    click(552., 310.);
    assert_eq!(
        events.borrow().as_slice(),
        &[("write".to_string(), 2, -1, "Čaj".to_string())]
    );
    ui.set_dialog(0);
    ui.window().take_snapshot().unwrap();
    ui.set_dialog(3);
    let list = ui.window().take_snapshot().unwrap();
    click(444., 100.);
    assert_eq!(
        events.borrow().last().unwrap(),
        &("jump".to_string(), 2, 1, String::new())
    );
    assert!(note.as_bytes() != list.as_bytes());
    ui.hide().unwrap();
}
