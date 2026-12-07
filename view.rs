//! メモ帳の画面。上からタブバー、ツールバー、本文エディタ、ステータスバー。
//! Under `rune dev`, edits to function bodies in this file patch live without restarting.

use rune::tok::{self, Theme, radius, type_};
use rune::{Color, Cx, El, ScrollSpec, TextStyle, Tx, col, el, row, text, text_input};

use crate::{Confirm, State};

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let t = tok::theme(dark);
    let mut root = col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(t.bg)
        .child(tab_bar(s, t, dark))
        .child(toolbar(s, t, dark))
        .child(el().w_full().h(1.0).fill(t.separator))
        .child(editor(s, t, dark))
        .child(status_bar(s, t));
    if let Some(confirm) = s.confirm {
        root = root.child(confirm_dialog(s, confirm, t, dark));
    }
    root
}

fn tab_bar(s: &State, t: Theme, dark: bool) -> El {
    let accent = tok::accent(0, dark);
    let mut tabs = row().key("tabs").role("tablist").gap(2.0).center_y();
    for tab in &s.tabs {
        let id = tab.id;
        let active = id == s.active;
        let title = tab.title();
        let dirty = tab.is_dirty();
        let close = row()
            .key(format!("tab-close-{id}"))
            .role("button")
            .label(format!("{title} を閉じる"))
            .size(18.0, 18.0)
            .center()
            .radius(radius::SM)
            .hover(t.hover)
            .on_press(move |s: &mut State| s.request_close_tab(id))
            .child(text("×").font(type_::LABEL).color(t.text_secondary));
        tabs = tabs.child(
            row()
                .key(format!("tab-{id}"))
                .role("tab")
                .label(title.clone())
                .checked(active)
                .h(30.0)
                .max_w(200.0)
                .pl(12.0)
                .pr(6.0)
                .gap(6.0)
                .center_y()
                .radius(radius::SM)
                .fill(if active { t.bg } else { t.card.alpha(0.0) })
                .hover(t.hover)
                .on_press_tx(move |s: &mut State, tx: &mut Tx| {
                    s.select(id);
                    tx.focus("editor", false);
                })
                .child(text(title).font(type_::LABEL).color(if active { t.text } else { t.text_secondary }).truncate())
                .child(text(if dirty { "●" } else { "" }).font(type_::LABEL).color(accent))
                .child(close),
        );
    }
    let new_tab = button("new-tab", "＋", "新しいタブ", t.text_secondary, t).on_press_tx(|s: &mut State, tx: &mut Tx| {
        s.new_tab();
        tx.focus("editor", false);
    });
    row()
        .key("tab-bar")
        .w_full()
        .h(40.0)
        .px(8.0)
        .gap(4.0)
        .center_y()
        .fill(t.card)
        .child(tabs.shrink().scroll_x())
        .child(new_tab)
}

fn toolbar(s: &State, t: Theme, dark: bool) -> El {
    let accent = tok::accent(0, dark);
    let id = s.active;
    let open = button("open", "開く", "ファイルを開く (Ctrl+O)", t.text, t).on_press_tx(|s: &mut State, tx: &mut Tx| crate::open(s, tx));
    let save = button("save", "保存", "保存 (Ctrl+S)", t.text, t)
        .on_press_tx(move |s: &mut State, tx: &mut Tx| crate::save(s, tx, id, false));
    let save_as = button("save-as", "名前を付けて保存", "名前を付けて保存 (Ctrl+Shift+S)", t.text, t)
        .on_press_tx(move |s: &mut State, tx: &mut Tx| crate::save_as(s, tx, id, false));

    let wrap_on = s.settings.wrap;
    let wrap = row()
        .key("wrap")
        .role("switch")
        .label("折り返し")
        .checked(wrap_on)
        .h(28.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .radius(radius::SM)
        .hover(t.hover)
        .on_press(|s: &mut State| s.toggle_wrap())
        .child(
            el().size(28.0, 16.0)
                .radius(8.0)
                .fill(if wrap_on { accent } else { t.control_off })
                .child(el().size(12.0, 12.0).radius(6.0).fill(t.knob).absolute(if wrap_on { 14.0 } else { 2.0 }, 2.0)),
        )
        .child(text("折り返し").font(type_::LABEL).color(t.text));

    let zoom_out = button("zoom-out", "A−", "縮小 (Ctrl+-)", if s.can_zoom_out() { t.text } else { t.text_secondary }, t)
        .on_press(|s: &mut State| s.zoom_out());
    let zoom_in = button("zoom-in", "A＋", "拡大 (Ctrl++)", if s.can_zoom_in() { t.text } else { t.text_secondary }, t)
        .on_press(|s: &mut State| s.zoom_in());
    let zoom_label = row()
        .key("zoom-reset")
        .role("button")
        .label("文字サイズを元に戻す (Ctrl+0)")
        .h(28.0)
        .w(52.0)
        .center()
        .radius(radius::SM)
        .hover(t.hover)
        .on_press(|s: &mut State| s.zoom_reset())
        .child(text(format!("{}%", s.settings.zoom_percent())).font(type_::LABEL).color(t.text_secondary));

    row()
        .key("toolbar")
        .w_full()
        .h(40.0)
        .px(8.0)
        .gap(4.0)
        .center_y()
        .justify_between()
        .child(row().gap(2.0).center_y().child(open).child(save).child(save_as))
        .child(
            row()
                .gap(2.0)
                .center_y()
                .child(wrap)
                .child(el().w(1.0).h(18.0).mx(6.0).fill(t.separator))
                .child(zoom_out)
                .child(zoom_label)
                .child(zoom_in),
        )
}

fn editor(s: &State, t: Theme, dark: bool) -> El {
    let accent = tok::accent(0, dark);
    let style = TextStyle { size: s.settings.font_size, line_height: 0.0, ..type_::BODY };
    let mut field = text_input(&s.current().editor, style)
        .key("editor")
        .label("本文")
        .placeholder("ここに入力…", t.text_secondary)
        .color(t.text)
        .caret(accent, accent.alpha(0.3))
        .min_h(300.0)
        .on_edit(|s: &mut State| &mut s.current_mut().editor)
        // Return は送信ではなく改行にする。
        .on_submit(|s: &mut State, _| s.current_mut().editor.insert("\n"));

    // 折り返しの切り替えでスクロール軸が変わるため、モードごとにキーを分けて作り直させる
    // （同じキーのまま scroll_xy → scroll に戻すと、横に伸びたレイアウトが残って折り返されない）。
    let scroller_key = if s.settings.wrap { "editor-scroll-wrap" } else { "editor-scroll-nowrap" };
    let scroller = col().key(scroller_key).w_full().grow(1.0).min_h(0.0).px(16.0).py(12.0);
    let scroller = if s.settings.wrap {
        // スペースのない長い英数字（URL など）も行末で折る。通常の単語はスペースで折れる。
        field = field.w_full().wrap_anywhere();
        scroller.scroll(ScrollSpec::default())
    } else {
        field = field.nowrap().min_w(200.0);
        scroller.scroll_xy()
    };
    scroller.child(field)
}

fn status_bar(s: &State, t: Theme) -> El {
    let tab = s.current();
    let chars = tab.editor.text.chars().count();
    let lines = tab.editor.text.lines().count().max(1);
    let left = match &s.notice {
        Some(msg) => text(msg.clone()).font(type_::LABEL).color(tok::accent(4, false)).truncate(),
        None => {
            let where_ = match &tab.path {
                Some(p) => p.display().to_string(),
                None => "未保存の新規ファイル".into(),
            };
            text(where_).font(type_::LABEL).color(t.text_secondary).truncate_head()
        }
    };
    let state = if tab.is_dirty() { "未保存の変更あり" } else { "保存済み" };
    row()
        .key("status")
        .w_full()
        .h(26.0)
        .px(12.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .fill(t.card)
        .child(left)
        .child(text(format!("{lines} 行 · {chars} 文字 · {state}")).font(type_::LABEL).color(t.text_secondary))
}

fn confirm_dialog(s: &State, confirm: Confirm, t: Theme, dark: bool) -> El {
    let accent = tok::accent(0, dark);
    let (message, detail) = match confirm {
        Confirm::CloseTab(id) => {
            let title = s.tabs.iter().find(|t| t.id == id).map(|t| t.title()).unwrap_or_default();
            (format!("「{title}」への変更を保存しますか？"), "保存しないと、変更内容は失われます。".to_string())
        }
        Confirm::Quit => {
            let names: Vec<String> = s.tabs.iter().filter(|t| t.is_dirty()).map(|t| t.title()).collect();
            ("保存していない変更があります。".to_string(), format!("このまま閉じると次のタブの内容は失われます: {}", names.join("、")))
        }
    };

    let mut buttons = row().gap(8.0).justify_end().w_full();
    match confirm {
        Confirm::CloseTab(id) => {
            buttons = buttons
                .child(dialog_button("confirm-cancel", "キャンセル", false, accent, t).on_press(|s: &mut State| s.confirm = None))
                .child(dialog_button("confirm-discard", "保存しない", false, accent, t).on_press(move |s: &mut State| {
                    s.confirm = None;
                    s.close_tab(id);
                }))
                .child(dialog_button("confirm-save", "保存", true, accent, t).on_press_tx(move |s: &mut State, tx: &mut Tx| {
                    s.confirm = None;
                    crate::save(s, tx, id, true);
                }));
        }
        Confirm::Quit => {
            buttons = buttons
                .child(dialog_button("confirm-cancel", "キャンセル", true, accent, t).on_press(|s: &mut State| s.confirm = None))
                .child(dialog_button("confirm-discard", "保存せずに閉じる", false, tok::accent(4, dark), t).on_press_tx(
                    |s: &mut State, tx: &mut Tx| {
                        s.confirm = None;
                        tx.close_window();
                    },
                ));
        }
    }

    let card = col()
        .key("confirm")
        .role("alertdialog")
        .label(message.clone())
        .w(400.0)
        .px(20.0)
        .py(20.0)
        .gap(10.0)
        .radius(radius::LG)
        .fill(t.card)
        .border(1.0, t.separator)
        .modal(false, |s: &mut State| s.confirm = None)
        .child(text(message).font(type_::TITLE).color(t.text).wrap())
        .child(text(detail).font(type_::BODY).color(t.text_secondary).wrap())
        .child(el().h(6.0))
        .child(buttons);

    col()
        .key("confirm-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(Color::BLACK.alpha(0.35))
        .child(card)
}

fn button(key: &'static str, label: &'static str, help: &'static str, color: Color, t: Theme) -> El {
    row()
        .key(key)
        .role("button")
        .label(help)
        .h(28.0)
        .px(10.0)
        .center_y()
        .radius(radius::SM)
        .hover(t.hover)
        .child(text(label).font(type_::LABEL).color(color))
}

fn dialog_button(key: &'static str, label: &'static str, primary: bool, accent: Color, t: Theme) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(30.0)
        .px(14.0)
        .center_y()
        .radius(radius::SM)
        .fill(if primary { accent } else { t.hover })
        .child(text(label).font(type_::LABEL).color(if primary { Color::WHITE } else { t.text }))
}
