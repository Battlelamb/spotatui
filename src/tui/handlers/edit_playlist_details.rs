use crate::core::action::Action;
use crate::core::app::{App, EditPlaylistDetailsFocus};
use crate::tui::event::Key;

pub fn handler(key: Key, app: &mut App) {
  match key {
    Key::Esc => close_form(app),
    Key::Tab => {
      app.view.edit_playlist_details_focus = match app.view.edit_playlist_details_focus {
        EditPlaylistDetailsFocus::Name => EditPlaylistDetailsFocus::Description,
        EditPlaylistDetailsFocus::Description => EditPlaylistDetailsFocus::Name,
      };
    }
    Key::Enter => submit(app),
    Key::Backspace => {
      active_field(app).pop();
    }
    Key::Char(c) if c != '\n' => {
      active_field(app).push(c);
    }
    _ => {}
  }
}

fn active_field(app: &mut App) -> &mut Vec<char> {
  match app.view.edit_playlist_details_focus {
    EditPlaylistDetailsFocus::Name => &mut app.view.edit_playlist_details_name,
    EditPlaylistDetailsFocus::Description => &mut app.view.edit_playlist_details_description,
  }
}

/// An untouched field means "leave the description alone": there is no
/// cached copy of the current one to diff against (see the view-state
/// field's doc comment), so blank is read as "no change" rather than "set it
/// to empty".
fn description_to_send(buffer: &[char]) -> Option<String> {
  let text: String = buffer.iter().collect();
  if text.is_empty() {
    None
  } else {
    Some(text)
  }
}

fn submit(app: &mut App) {
  let name: String = app
    .view
    .edit_playlist_details_name
    .iter()
    .collect::<String>()
    .trim()
    .to_string();
  if name.is_empty() {
    return;
  }
  let description = description_to_send(&app.view.edit_playlist_details_description);
  let id = app.view.edit_playlist_details_id.clone();
  app.apply(Action::EditPlaylistDetails {
    id,
    name,
    description,
  });
  close_form(app);
}

fn close_form(app: &mut App) {
  app.pop_navigation_stack();
  app.clear_edit_playlist_details_form_state();
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::core::app::{ActiveBlock, RouteId};
  use crate::core::user_config::UserConfig;
  use crate::infra::network::IoEvent;
  use std::sync::mpsc::{channel, Receiver};
  use std::time::SystemTime;

  fn app_on_the_edit_form(id: &str, name: &str) -> (App, Receiver<IoEvent>) {
    let (tx, rx) = channel();
    let mut app = App::new(tx, UserConfig::new(), Some(SystemTime::now()));
    app.view.edit_playlist_details_id = id.to_string();
    app.view.edit_playlist_details_name = name.chars().collect();
    app.push_navigation_stack(
      RouteId::EditPlaylistDetails,
      ActiveBlock::EditPlaylistDetailsForm,
    );
    (app, rx)
  }

  fn type_chars(app: &mut App, text: &str) {
    for c in text.chars() {
      handler(Key::Char(c), app);
    }
  }

  #[test]
  fn esc_closes_and_resets_the_form() {
    let (mut app, rx) = app_on_the_edit_form("abc123", "Road Trip");

    handler(Key::Esc, &mut app);

    assert!(app.view.edit_playlist_details_id.is_empty());
    assert!(app.view.edit_playlist_details_name.is_empty());
    assert_eq!(app.get_current_route().id, RouteId::Home);
    assert!(rx.try_recv().is_err(), "closing the form asks for nothing");
  }

  #[test]
  fn tab_switches_focus_and_typing_edits_the_focused_field() {
    let (mut app, _rx) = app_on_the_edit_form("abc123", "Road Trip");

    handler(Key::Tab, &mut app);
    type_chars(&mut app, "Summer 2026");

    assert_eq!(
      app
        .view
        .edit_playlist_details_name
        .iter()
        .collect::<String>(),
      "Road Trip",
      "name field is untouched while description has focus"
    );
    assert_eq!(
      app
        .view
        .edit_playlist_details_description
        .iter()
        .collect::<String>(),
      "Summer 2026"
    );
  }

  #[test]
  fn backspace_edits_only_the_focused_field() {
    let (mut app, _rx) = app_on_the_edit_form("abc123", "Road Trip");

    handler(Key::Backspace, &mut app);

    assert_eq!(
      app
        .view
        .edit_playlist_details_name
        .iter()
        .collect::<String>(),
      "Road Tri"
    );
  }

  #[test]
  fn enter_on_a_named_form_dispatches_and_closes_the_form() {
    let (mut app, rx) = app_on_the_edit_form("37i9dQZF1DXcBWIGoYBM5M", "Road Trip");
    handler(Key::Tab, &mut app);
    type_chars(&mut app, "Summer 2026");

    handler(Key::Enter, &mut app);

    // The dispatched event's own content (id/name/description) is covered by
    // `edit_playlist_details_dispatches_update` in `core::action::tests`,
    // which exercises `Action::EditPlaylistDetails` directly; this only
    // checks that *something* went out and the form closed.
    assert!(rx.try_recv().is_ok(), "expected a dispatch");
    assert_eq!(app.get_current_route().id, RouteId::Home);
  }

  #[test]
  fn description_to_send_reads_an_untouched_field_as_no_change() {
    assert_eq!(description_to_send(&[]), None);
    let typed: Vec<char> = "Summer 2026".chars().collect();
    assert_eq!(description_to_send(&typed), Some("Summer 2026".to_string()));
  }

  #[test]
  fn enter_on_a_blank_name_does_not_submit() {
    let (mut app, rx) = app_on_the_edit_form("abc123", "");

    handler(Key::Enter, &mut app);

    assert_eq!(app.get_current_route().id, RouteId::EditPlaylistDetails);
    assert!(rx.try_recv().is_err());
  }
}
