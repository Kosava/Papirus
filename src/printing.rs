use super::*;

/// Štampači iz CUPS-a: (imena, podrazumevani).
fn list_printers() -> (Vec<String>, Option<String>) {
    let list = std::process::Command::new("lpstat")
        .arg("-e")
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let def = std::process::Command::new("lpstat")
        .arg("-d")
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .split(':')
                .nth(1)
                .map(|x| x.trim().to_string())
        })
        .filter(|d| !d.is_empty());
    (list, def)
}

/// Argumenti za `lp`.
fn print_args(
    printer: &str,
    range: &str,
    copies: i32,
    duplex: bool,
    fit: bool,
    path: &Path,
) -> Vec<String> {
    let mut a = vec![
        "-d".to_string(),
        printer.to_string(),
        "-n".to_string(),
        copies.to_string(),
    ];
    let range: String = range.split_whitespace().collect();
    if !range.is_empty() {
        a.push("-o".into());
        a.push(format!("page-ranges={range}"));
    }
    if duplex {
        a.push("-o".into());
        a.push("sides=two-sided-long-edge".into());
    }
    if fit {
        a.push("-o".into());
        a.push("fit-to-page".into());
    }
    a.push("--".into());
    a.push(path.to_string_lossy().into_owned());
    a
}

impl App {
    // ---------- štampa ----------

    pub(super) fn toast(&self, msg: &str) {
        let Some(ui) = self.ui.upgrade() else { return };
        ui.set_toast(msg.into());
        let weak = self.ui.clone();
        slint::Timer::single_shot(Duration::from_secs(4), move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_toast("".into());
            }
        });
    }

    pub(super) fn open_print(&self) {
        if self.ui.upgrade().is_some_and(|ui| ui.get_dirty()) || self.editor.busy() {
            self.toast("Sačuvaj kopiju pre štampanja");
            return;
        }
        let Some(ui) = self.ui.upgrade() else { return };
        if self.cur_path.borrow().is_none() || self.v.borrow().sizes.is_empty() {
            return;
        }
        ui.set_print_status("".into());
        ui.set_print_open(true);
        // lpstat može da potraje ako CUPS ne radi, pa ide u pozadinu
        std::thread::spawn(|| {
            let (list, def) = list_printers();
            post(move |app| app.on_printers(list, def));
        });
    }

    pub(super) fn on_printers(&self, list: Vec<String>, def: Option<String>) {
        let Some(ui) = self.ui.upgrade() else { return };
        let idx = def
            .and_then(|d| list.iter().position(|p| *p == d))
            .unwrap_or(0) as i32;
        if list.is_empty() {
            ui.set_print_status("Nije pronađen nijedan štampač (da li CUPS radi?)".into());
        }
        ui.set_printers(ModelRc::from(Rc::new(VecModel::from(
            list.into_iter().map(SharedString::from).collect::<Vec<_>>(),
        ))));
        ui.set_printer_default(idx);
    }

    pub(super) fn print_submit(
        &self,
        printer: String,
        range: String,
        copies: i32,
        duplex: bool,
        fit: bool,
    ) {
        let Some(ui) = self.ui.upgrade() else { return };
        let Some(path) = self.cur_path.borrow().clone() else {
            return;
        };
        let range = range.trim().to_string();
        let valid = range
            .chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == '-' || c == ' ');
        if !valid {
            ui.set_print_status("Strane: koristi oblik 1-3,5".into());
            return;
        }
        if printer.is_empty() {
            ui.set_print_status("Izaberi štampač".into());
            return;
        }
        ui.set_print_status("Šaljem…".into());
        let args = print_args(&printer, &range, copies.clamp(1, 99), duplex, fit, &path);
        std::thread::spawn(move || {
            let res = std::process::Command::new("lp").args(&args).output();
            let out = match res {
                Ok(o) if o.status.success() => {
                    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
                }
                Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    Err("Komanda „lp“ ne postoji — instaliraj CUPS (paket „cups“).".to_string())
                }
                Err(e) => Err(e.to_string()),
            };
            post(move |app| app.on_print_done(out));
        });
    }

    pub(super) fn on_print_done(&self, res: Result<String, String>) {
        let Some(ui) = self.ui.upgrade() else { return };
        match res {
            Ok(msg) => {
                ui.set_print_open(false);
                self.toast(if msg.is_empty() {
                    "Poslato na štampu"
                } else {
                    &msg
                });
            }
            Err(e) => ui.set_print_status(if e.is_empty() {
                "Štampa nije uspela".into()
            } else {
                e.into()
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplex_and_page_ranges() {
        assert_eq!(
            print_args("Office", "1 - 3, 5", 2, true, true, Path::new("x.pdf")),
            [
                "-d",
                "Office",
                "-n",
                "2",
                "-o",
                "page-ranges=1-3,5",
                "-o",
                "sides=two-sided-long-edge",
                "-o",
                "fit-to-page",
                "--",
                "x.pdf"
            ]
        );
    }
    #[test]
    fn filename_is_one_argument_after_options() {
        assert_eq!(
            print_args("Printer", " ", 1, false, false, Path::new("-my book.pdf")),
            ["-d", "Printer", "-n", "1", "--", "-my book.pdf"]
        );
    }
}
