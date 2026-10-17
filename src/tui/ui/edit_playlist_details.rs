use crate::core::app::{App, EditPlaylistDetailsFocus};
use crate::tui::theme::{EmphasisExt, ThemeExt};
use ratatui::{
  layout::{Constraint, Direction, Layout, Rect},
  style::{Modifier, Style},
  text::Span,
  widgets::{Block, Borders, Clear, Paragraph},
  Frame,
};

fn centered_rect(bounds: Rect, width_pct: u16, height_pct: u16) -> Rect {
  let width = (bounds.width * width_pct / 100).max(1);
  let height = (bounds.height * height_pct / 100).max(1);
  let x = bounds.x + bounds.width.saturating_sub(width) / 2;
  let y = bounds.y + bounds.height.saturating_sub(height) / 3;
  Rect::new(x, y, width, height)
}

pub fn draw_edit_playlist_details_form(f: &mut Frame<'_>, app: &App) {
  let area = centered_rect(f.area(), 60, 40);
  f.render_widget(Clear, area);
  let theme = &app.user_config.theme;

  let block = Block::default()
    .title(Span::styled(
      "Edit Playlist Details (Tab to switch field, Esc to cancel)",
      Style::default()
        .fg(theme.header.into())
        .add_modifier(app.user_config.behavior.emphasis(Modifier::BOLD)),
    ))
    .borders(Borders::ALL)
    .style(theme.base_style())
    .border_style(Style::default().fg(theme.active.into()));
  f.render_widget(block, area);

  let inner = Layout::default()
    .direction(Direction::Vertical)
    .margin(2)
    .constraints([
      Constraint::Length(1),
      Constraint::Length(3),
      Constraint::Length(1),
      Constraint::Length(3),
      Constraint::Length(1),
    ])
    .split(area);

  let focus = app.view.edit_playlist_details_focus;
  let field_style = |focused: bool| {
    if focused {
      Style::default().fg(theme.active.into())
    } else {
      Style::default().fg(theme.inactive.into())
    }
  };

  f.render_widget(Paragraph::new("Name:").style(theme.base_style()), inner[0]);
  let name_text: String = app.view.edit_playlist_details_name.iter().collect();
  f.render_widget(
    Paragraph::new(name_text).style(theme.base_style()).block(
      Block::default()
        .borders(Borders::ALL)
        .border_style(field_style(focus == EditPlaylistDetailsFocus::Name)),
    ),
    inner[1],
  );

  f.render_widget(
    Paragraph::new("Description (blank keeps the current one):").style(theme.base_style()),
    inner[2],
  );
  let description_text: String = app.view.edit_playlist_details_description.iter().collect();
  f.render_widget(
    Paragraph::new(description_text)
      .style(theme.base_style())
      .block(
        Block::default()
          .borders(Borders::ALL)
          .border_style(field_style(focus == EditPlaylistDetailsFocus::Description)),
      ),
    inner[3],
  );

  f.render_widget(
    Paragraph::new("Press Enter to save, Esc to cancel")
      .style(Style::default().fg(theme.inactive.into())),
    inner[4],
  );
}
