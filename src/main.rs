//! シンプルなメモ帳: タブで複数の文書を開き、.txt ファイルへ保存する。
//! 折り返しの有無と文字サイズは設定ファイルに保存され、次回起動時にも引き継がれる。
//! `cargo run` でウィンドウを開き、`cargo run -- --snap preview.png --scene sample` でヘッドレス描画。

#![forbid(unsafe_code)]
// exe をダブルクリックなどで起動したときにコンソール ウィンドウを出さない。
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod view;

use std::fs;
use std::path::{Path, PathBuf};

use rune::{App, AppSpec, CloseResponse, FileDialogOptions, KeyEvent, TextEdit, Tx};

/// 文字サイズの段階。拡大/縮小で 1 段ずつ移動する。
pub const FONT_SIZES: &[f32] = &[9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 40.0, 48.0];
/// 100% に当たる文字サイズ。
pub const DEFAULT_FONT_SIZE: f32 = 14.0;

/// 次回起動時にも引き継ぐ設定。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub wrap: bool,
    pub font_size: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { wrap: true, font_size: DEFAULT_FONT_SIZE }
    }
}

impl Settings {
    /// `key=value` 形式の行から読む。知らない行や壊れた値は無視して既定値のまま。
    fn parse(src: &str) -> Settings {
        let mut s = Settings::default();
        for line in src.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            match key.trim() {
                "wrap" => s.wrap = value.trim() != "false",
                "font_size" => {
                    if let Ok(v) = value.trim().parse::<f32>() {
                        s.font_size = nearest_size(v);
                    }
                }
                _ => {}
            }
        }
        s
    }

    fn serialize(&self) -> String {
        format!("wrap={}\nfont_size={}\n", self.wrap, self.font_size)
    }

    /// 100% を基準にした表示倍率。
    pub fn zoom_percent(&self) -> u32 {
        (self.font_size / DEFAULT_FONT_SIZE * 100.0).round() as u32
    }
}

fn nearest_size(v: f32) -> f32 {
    *FONT_SIZES
        .iter()
        .min_by(|a, b| (*a - v).abs().total_cmp(&(*b - v).abs()))
        .unwrap()
}

pub struct Tab {
    pub id: u32,
    pub editor: TextEdit,
    /// 最後に保存 (または読み込み) した内容。`editor.text` と違えば未保存。
    pub saved: String,
    /// 保存先。まだ一度も保存していなければ `None`。
    pub path: Option<PathBuf>,
    /// 無題タブの番号 (「無題 1」など)。
    untitled: u32,
}

impl Tab {
    pub fn title(&self) -> String {
        match self.path.as_ref().and_then(|p| p.file_name()) {
            Some(name) => name.to_string_lossy().into_owned(),
            None => format!("無題 {}", self.untitled),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.editor.text != self.saved
    }
}

/// 確認ダイアログで尋ねていること。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirm {
    /// 未保存のタブを閉じようとした。
    CloseTab(u32),
    /// 未保存のタブがある状態でウィンドウを閉じようとした。
    Quit,
}

pub struct State {
    /// 常に 1 つ以上ある。
    pub tabs: Vec<Tab>,
    pub active: u32,
    pub settings: Settings,
    pub confirm: Option<Confirm>,
    /// 保存失敗などの通知。
    pub notice: Option<String>,
    next_id: u32,
    next_untitled: u32,
    /// 設定ファイルの場所。`None` ならメモリ上だけ (テスト用)。
    settings_path: Option<PathBuf>,
}

impl State {
    pub fn in_memory() -> State {
        State::with(Settings::default(), None)
    }

    /// 設定ファイルを読んで起動する。
    pub fn load() -> State {
        let path = data_dir().map(|d| d.join("settings.txt"));
        State::load_from(path)
    }

    fn load_from(settings_path: Option<PathBuf>) -> State {
        let settings = settings_path
            .as_ref()
            .and_then(|p| fs::read_to_string(p).ok())
            .map(|src| Settings::parse(&src))
            .unwrap_or_default();
        State::with(settings, settings_path)
    }

    fn with(settings: Settings, settings_path: Option<PathBuf>) -> State {
        let mut s = State {
            tabs: Vec::new(),
            active: 0,
            settings,
            confirm: None,
            notice: None,
            next_id: 1,
            next_untitled: 1,
            settings_path,
        };
        s.new_tab();
        // 起動直後からすぐ入力できるよう、最初のフレームで本文にフォーカスを当てる。
        s.current_mut().editor.focused = true;
        s
    }

    // ---- タブ ----

    pub fn current(&self) -> &Tab {
        self.tabs.iter().find(|t| t.id == self.active).unwrap_or(&self.tabs[0])
    }

    pub fn current_mut(&mut self) -> &mut Tab {
        let i = self.tabs.iter().position(|t| t.id == self.active).unwrap_or(0);
        &mut self.tabs[i]
    }

    fn tab_mut(&mut self, id: u32) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn new_tab(&mut self) {
        let id = self.next_id;
        self.next_id += 1;
        let untitled = self.next_untitled;
        self.next_untitled += 1;
        self.tabs.push(Tab { id, editor: TextEdit::new(""), saved: String::new(), path: None, untitled });
        self.active = id;
    }

    pub fn select(&mut self, id: u32) {
        if self.tabs.iter().any(|t| t.id == id) {
            self.active = id;
        }
    }

    /// タブを閉じる。未保存なら閉じずに確認ダイアログを出す。
    pub fn request_close_tab(&mut self, id: u32) {
        match self.tabs.iter().find(|t| t.id == id) {
            Some(tab) if tab.is_dirty() => {
                self.active = id;
                self.confirm = Some(Confirm::CloseTab(id));
            }
            Some(_) => self.close_tab(id),
            None => {}
        }
    }

    /// 確認なしで閉じる。最後のタブを閉じたら空のタブを作り直す。
    pub fn close_tab(&mut self, id: u32) {
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
        self.tabs.remove(i);
        if self.tabs.is_empty() {
            self.next_untitled = 1;
            self.new_tab();
        } else if self.active == id {
            self.active = self.tabs[i.min(self.tabs.len() - 1)].id;
        }
    }

    pub fn has_unsaved(&self) -> bool {
        self.tabs.iter().any(Tab::is_dirty)
    }

    // ---- ファイル ----

    /// `path` に書き込み、成功したらタブの保存先と保存済み内容を更新する。
    pub fn save_tab_to(&mut self, id: u32, path: PathBuf) -> bool {
        let path = with_txt_extension(path);
        let Some(tab) = self.tab_mut(id) else { return false };
        match fs::write(&path, &tab.editor.text) {
            Ok(()) => {
                tab.saved = tab.editor.text.clone();
                tab.path = Some(path);
                self.notice = None;
                true
            }
            Err(e) => {
                self.notice = Some(format!("保存できませんでした: {e}"));
                false
            }
        }
    }

    /// ファイルを新しいタブで開く。すでに開いていればそのタブを選ぶ。
    /// 今のタブが空の無題タブなら、そこに読み込む。
    pub fn open_path(&mut self, path: PathBuf) {
        if let Some(tab) = self.tabs.iter().find(|t| t.path.as_deref() == Some(path.as_path())) {
            self.active = tab.id;
            return;
        }
        let text = match fs::read(&path) {
            Ok(bytes) => String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()),
            Err(e) => {
                self.notice = Some(format!("開けませんでした: {e}"));
                return;
            }
        };
        let cur = self.current();
        if !(cur.path.is_none() && cur.editor.text.is_empty()) {
            self.new_tab();
        }
        let tab = self.current_mut();
        tab.editor = TextEdit::new(text.clone());
        tab.saved = text;
        tab.path = Some(path);
        self.notice = None;
    }

    // ---- 表示設定 ----

    pub fn toggle_wrap(&mut self) {
        self.settings.wrap = !self.settings.wrap;
        self.save_settings();
    }

    pub fn zoom_in(&mut self) {
        let cur = self.settings.font_size;
        if let Some(&next) = FONT_SIZES.iter().find(|&&v| v > cur) {
            self.settings.font_size = next;
            self.save_settings();
        }
    }

    pub fn zoom_out(&mut self) {
        let cur = self.settings.font_size;
        if let Some(&prev) = FONT_SIZES.iter().rev().find(|&&v| v < cur) {
            self.settings.font_size = prev;
            self.save_settings();
        }
    }

    pub fn zoom_reset(&mut self) {
        self.settings.font_size = DEFAULT_FONT_SIZE;
        self.save_settings();
    }

    pub fn can_zoom_in(&self) -> bool {
        self.settings.font_size < *FONT_SIZES.last().unwrap()
    }

    pub fn can_zoom_out(&self) -> bool {
        self.settings.font_size > FONT_SIZES[0]
    }

    fn save_settings(&self) {
        if let Some(path) = &self.settings_path {
            if let Some(dir) = path.parent() {
                let _ = fs::create_dir_all(dir);
            }
            let _ = fs::write(path, self.settings.serialize());
        }
    }
}

/// 拡張子がなければ `.txt` を付ける。
fn with_txt_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_some() { path } else { path.with_extension("txt") }
}

fn txt_options(title: &str, file_name: Option<String>, directory: Option<&Path>) -> FileDialogOptions {
    FileDialogOptions {
        title: title.into(),
        file_name,
        directory: directory.map(Path::to_path_buf),
        ..Default::default()
    }
    .filter("テキスト ファイル", &["txt"])
}

// ---- ダイアログを伴う操作 (Tx が必要なもの) ----

/// 保存。保存先が未定なら「名前を付けて保存」になる。`then_close` なら保存後にタブを閉じる。
pub fn save(s: &mut State, tx: &mut Tx, id: u32, then_close: bool) {
    let Some(path) = s.tabs.iter().find(|t| t.id == id).and_then(|t| t.path.clone()) else {
        return save_as(s, tx, id, then_close);
    };
    if s.save_tab_to(id, path) && then_close {
        s.close_tab(id);
    }
}

pub fn save_as(s: &mut State, tx: &mut Tx, id: u32, then_close: bool) {
    let Some(tab) = s.tabs.iter().find(|t| t.id == id) else { return };
    let name = match &tab.path {
        Some(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()),
        None => Some(format!("{}.txt", tab.title())),
    };
    let dir = tab.path.as_deref().and_then(Path::parent);
    tx.save_file(txt_options("名前を付けて保存", name, dir), move |s: &mut State, result, _| match result {
        Ok(Some(path)) => {
            if s.save_tab_to(id, path) && then_close {
                s.close_tab(id);
            }
        }
        Ok(None) => {}
        Err(e) => s.notice = Some(format!("保存ダイアログを開けませんでした: {e}")),
    });
}

pub fn open(_: &mut State, tx: &mut Tx) {
    tx.open_file(txt_options("開く", None, None), |s: &mut State, result, _| match result {
        Ok(Some(path)) => s.open_path(path),
        Ok(None) => {}
        Err(e) => s.notice = Some(format!("ファイルを開くダイアログを開けませんでした: {e}")),
    });
}

/// ウィンドウの閉じるボタン / Alt+F4。未保存があれば確認ダイアログを出して待つ。
fn on_close_request(s: &mut State, _: &mut Tx) -> CloseResponse {
    if s.has_unsaved() {
        s.confirm = Some(Confirm::Quit);
        CloseResponse::Defer
    } else {
        CloseResponse::Close
    }
}

/// キーボード ショートカット。
fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.confirm.is_some() {
        return false;
    }
    let id = s.active;
    if ev.is_command('s') {
        if ev.mods.shift { save_as(s, tx, id, false) } else { save(s, tx, id, false) }
    } else if ev.is_command('o') {
        open(s, tx);
    } else if ev.is_command('t') || ev.is_command('n') {
        s.new_tab();
        tx.focus("editor", false);
    } else if ev.is_command('w') {
        s.request_close_tab(id);
    } else if ev.is_command('=') || ev.is_command('+') || ev.is_command(';') {
        s.zoom_in();
    } else if ev.is_command('-') {
        s.zoom_out();
    } else if ev.is_command('0') {
        s.zoom_reset();
    } else {
        return false;
    }
    true
}

/// Windows は `%APPDATA%\my-memo`、それ以外は `~/.my-memo`。環境変数 `MY_MEMO_DIR` で変更可。
fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("MY_MEMO_DIR") {
        return Some(dir.into());
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return Some(PathBuf::from(appdata).join("my-memo"));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".my-memo"))
}

fn sample() -> State {
    let mut s = State::in_memory();
    s.current_mut().editor = TextEdit::new("買い物リスト\n- 牛乳\n- 卵\n- パン");
    s.current_mut().path = Some(PathBuf::from("買い物.txt"));
    s.current_mut().saved = s.current().editor.text.clone();
    s.new_tab();
    s.current_mut().editor = TextEdit::new(
        "会議メモ\n来週の月曜 10:00 から定例。資料は金曜までに共有する。長い行は設定に応じて折り返して表示されます。",
    );
    s
}

fn main() {
    let spec = AppSpec::<State> {
        scenes: &[
            ("sample", |s| *s = sample()),
            ("confirm", |s| {
                *s = sample();
                s.confirm = Some(Confirm::Quit);
            }),
        ],
        ..AppSpec::new("メモ帳", (760.0, 520.0), State::load, view::view)
    };
    App::new(spec).on_close_request(on_close_request).on_key_capture(on_key).run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    fn runtime() -> Runtime<State> {
        let env = Env { system_dark: false, scale: 2.0 };
        let mut rt = Runtime::new(State::in_memory(), view::view, (760.0, 520.0), env);
        rt.frame(0.0);
        rt
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("my-memo-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn starts_with_one_clean_untitled_tab() {
        let rt = runtime();
        assert_eq!(rt.state.tabs.len(), 1);
        assert_eq!(rt.state.current().title(), "無題 1");
        assert!(!rt.state.has_unsaved());
    }

    #[test]
    fn editor_is_focused_on_startup() {
        let mut rt = runtime();
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.state.current().editor.focused, "起動直後に本文へフォーカスが当たっていない");
    }

    #[test]
    fn tabs_open_select_and_close() {
        let mut rt = runtime();
        let first = rt.state.active;
        rt.click("new-tab");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.tabs.len(), 2);
        assert_ne!(rt.state.active, first);

        rt.click(&format!("tab-{first}"));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active, first);

        rt.click(&format!("tab-close-{first}"));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.tabs.len(), 1, "a clean tab closes without asking");
        assert!(rt.state.confirm.is_none());
    }

    #[test]
    fn closing_a_dirty_tab_asks_first() {
        let mut rt = runtime();
        let id = rt.state.active;
        rt.state.current_mut().editor = TextEdit::new("下書き");
        rt.frame(1.0 / 60.0);
        rt.click(&format!("tab-close-{id}"));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.confirm, Some(Confirm::CloseTab(id)));

        rt.click("confirm-cancel");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.confirm, None);
        assert_eq!(rt.state.current().editor.text, "下書き", "cancel keeps the text");

        rt.click(&format!("tab-close-{id}"));
        rt.frame(1.0 / 60.0);
        rt.click("confirm-discard");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.tabs.len(), 1);
        assert_eq!(rt.state.current().editor.text, "", "discarding leaves a fresh tab");
    }

    #[test]
    fn closing_the_window_with_unsaved_text_asks_first() {
        let mut s = State::in_memory();
        let mut tx = Tx::default();
        assert_eq!(on_close_request(&mut s, &mut tx), CloseResponse::Close);
        s.current_mut().editor = TextEdit::new("未保存");
        assert_eq!(on_close_request(&mut s, &mut tx), CloseResponse::Defer);
        assert_eq!(s.confirm, Some(Confirm::Quit));
    }

    #[test]
    fn save_writes_a_txt_file_and_clears_dirty() {
        let dir = temp_dir("save");
        let mut s = State::in_memory();
        s.current_mut().editor = TextEdit::new("こんにちは");
        assert!(s.current().is_dirty());
        let id = s.active;
        assert!(s.save_tab_to(id, dir.join("hello")));
        let path = dir.join("hello.txt");
        assert_eq!(fs::read_to_string(&path).unwrap(), "こんにちは");
        assert_eq!(s.current().path.as_deref(), Some(path.as_path()));
        assert_eq!(s.current().title(), "hello.txt");
        assert!(!s.current().is_dirty());

        // 開き直すと同じ内容のタブになる。空の無題タブはそのまま使う。
        let mut s2 = State::in_memory();
        s2.open_path(path);
        assert_eq!(s2.tabs.len(), 1);
        assert_eq!(s2.current().editor.text, "こんにちは");
        assert!(!s2.current().is_dirty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn zoom_steps_through_sizes_and_stops_at_the_ends() {
        let mut s = State::in_memory();
        assert_eq!(s.settings.zoom_percent(), 100);
        s.zoom_in();
        assert_eq!(s.settings.font_size, 16.0);
        for _ in 0..50 { s.zoom_in(); }
        assert_eq!(s.settings.font_size, 48.0);
        assert!(!s.can_zoom_in());
        for _ in 0..50 { s.zoom_out(); }
        assert_eq!(s.settings.font_size, 9.0);
        s.zoom_reset();
        assert_eq!(s.settings.font_size, DEFAULT_FONT_SIZE);
    }

    #[test]
    fn settings_persist_across_launches() {
        let dir = temp_dir("settings");
        let path = dir.join("settings.txt");
        let mut s = State::load_from(Some(path.clone()));
        assert_eq!(s.settings, Settings::default());
        s.toggle_wrap();
        s.zoom_in();
        s.zoom_in();

        let reloaded = State::load_from(Some(path));
        assert_eq!(reloaded.settings, Settings { wrap: false, font_size: 18.0 });
        assert!(!reloaded.has_unsaved(), "unsaved text is not carried over");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_settings_fall_back_to_defaults() {
        let s = Settings::parse("wrap=maybe\nfont_size=abc\nunknown=1");
        assert!(s.wrap);
        assert_eq!(s.font_size, DEFAULT_FONT_SIZE);
        assert_eq!(Settings::parse("font_size=15").font_size, 14.0, "snaps to a step");
    }

    #[test]
    fn wrap_button_toggles_wrapping() {
        let mut rt = runtime();
        rt.click("wrap");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.settings.wrap);
        rt.click("zoom-in");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.settings.font_size, 16.0);
    }

    #[test]
    fn wrapping_can_be_turned_back_on() {
        // 状態を先に作る（起動後に rt.state を直接書き換えてもビューは再構築されない）。
        let mut st = State::in_memory();
        st.current_mut().editor = rune::TextEdit::new("あいうえお漢字テスト、".repeat(400));
        let mut rt = Runtime::new(st, view::view, (760.0, 520.0), Env { system_dark: false, scale: 2.0 });
        rt.frame(1.0 / 60.0);
        let size = |rt: &Runtime<State>| {
            let r = rt.presented("editor").unwrap().0;
            (r[2], r[3])
        };
        let (w, h) = size(&rt);
        assert!(w <= 760.0 && h > 300.0, "wrapped at viewport width: {w}x{h}");
        rt.click("wrap");
        let (w_off, h_off) = size(&rt);
        assert!(w_off > 760.0 && h_off <= 300.0, "nowrap overflows sideways: {w_off}x{h_off}");
        rt.click("wrap");
        assert_eq!(size(&rt), (w, h), "turning wrap back on must wrap again");
    }

    #[test]
    fn long_words_without_spaces_wrap_too() {
        for txt in ["abcdefghij".repeat(800), "https://example.com/path?q=1&x=2/".repeat(200), "hello world foo bar ".repeat(400)] {
            let mut st = State::in_memory();
            st.current_mut().editor = rune::TextEdit::new(txt.clone());
            let mut rt = Runtime::new(st, view::view, (760.0, 520.0), Env { system_dark: false, scale: 2.0 });
            rt.frame(1.0 / 60.0);
            let r = rt.presented("editor").unwrap().0;
            assert!(r[2] <= 760.0 && r[3] > 300.0, "{} は折り返されるはず: {}x{}", &txt[..10], r[2], r[3]);
        }
    }
}
