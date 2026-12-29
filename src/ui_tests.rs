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
