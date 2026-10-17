use crate::core::user_config::ColumnSpec;

use super::tables::ColumnId;
use super::util::get_percentage_width;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TableColumnSet {
  Songs,
  AlbumTracks,
  Albums,
  Podcasts,
  Episodes,
  RecentlyPlayed,
}

#[derive(Clone, Copy, PartialEq)]
enum WidthSpec {
  Fixed(u16),
  Percent(f32),
  PercentMinus(f32, u16),
}

#[derive(Clone, Copy)]
struct ColumnDef {
  id: &'static str,
  header: &'static str,
  width: WidthSpec,
  column_id: ColumnId,
  /// Drop order on a narrow terminal: 0 is never dropped, higher numbers are
  /// dropped first. See [`narrow_column_ids`].
  priority: u8,
}

/// The legible floor for a flexible (percent-based) column; a `Fixed` column
/// always needs its exact width instead. Used only to decide whether the
/// *default* column set for a table fits a narrow terminal — see
/// [`narrow_column_ids`].
const MIN_FLEX_COLUMN_WIDTH: u16 = 6;

#[derive(Clone)]
pub struct ResolvedColumn {
  pub id: String,
  pub header: String,
  pub width: u16,
  pub column_id: ColumnId,
}

pub fn resolve_columns(
  table: TableColumnSet,
  layout_width: u16,
  configured: &[ColumnSpec],
) -> Vec<ResolvedColumn> {
  let specs = if configured.is_empty() {
    default_specs(table, layout_width)
  } else {
    configured.to_vec()
  };

  specs
    .iter()
    .filter_map(|spec| {
      let def = column_def(table, &spec.id)?;
      Some(ResolvedColumn {
        id: spec.id.clone(),
        header: spec
          .header
          .clone()
          .unwrap_or_else(|| def.header.to_string()),
        width: spec.width.unwrap_or_else(|| {
          spec.width_percent.map_or_else(
            || resolve_width(layout_width, def.width),
            |pct| get_percentage_width(layout_width, pct / 100.0),
          )
        }),
        column_id: def.column_id,
      })
    })
    .collect()
}

fn default_specs(table: TableColumnSet, layout_width: u16) -> Vec<ColumnSpec> {
  narrow_column_ids(table, layout_width)
    .into_iter()
    .map(|id| ColumnSpec {
      id: id.to_string(),
      ..Default::default()
    })
    .collect()
}

/// The default column ids for `table`, dropping the least essential ones
/// (highest [`ColumnDef::priority`] first, never a priority-0 column) until
/// what remains fits `layout_width` at each flexible column's legible
/// minimum. Leaves user-configured column lists alone entirely — this only
/// shapes the built-in defaults a table falls back to.
fn narrow_column_ids(table: TableColumnSet, layout_width: u16) -> Vec<&'static str> {
  let defs = column_defs(table);
  let mut ids = default_column_ids(table).to_vec();

  loop {
    let min_width: u16 = ids
      .iter()
      .filter_map(|id| defs.iter().find(|def| def.id == *id))
      .map(|def| match def.width {
        WidthSpec::Fixed(width) => width,
        WidthSpec::Percent(_) | WidthSpec::PercentMinus(_, _) => MIN_FLEX_COLUMN_WIDTH,
      })
      .sum();
    if min_width <= layout_width.max(1) {
      break;
    }

    let drop_at = ids
      .iter()
      .enumerate()
      .filter_map(|(i, id)| {
        defs
          .iter()
          .find(|def| def.id == *id)
          .map(|def| (i, def.priority))
      })
      .filter(|(_, priority)| *priority > 0)
      .max_by_key(|(_, priority)| *priority)
      .map(|(i, _)| i);

    match drop_at {
      Some(i) => {
        ids.remove(i);
      }
      None => break, // Nothing left is droppable; let it render as tight as it gets.
    }
  }

  ids
}

fn default_column_ids(table: TableColumnSet) -> &'static [&'static str] {
  match table {
    TableColumnSet::Songs => &["liked", "title", "artist", "album", "length"],
    TableColumnSet::AlbumTracks => &["liked", "index", "title", "artist", "length"],
    TableColumnSet::Albums => &["title", "artist", "date"],
    TableColumnSet::Podcasts => &["title", "publisher"],
    TableColumnSet::Episodes => &["played", "date", "title", "duration"],
    TableColumnSet::RecentlyPlayed => &["liked", "title", "artist", "length"],
  }
}

fn resolve_width(layout_width: u16, spec: WidthSpec) -> u16 {
  match spec {
    WidthSpec::Fixed(width) => width,
    WidthSpec::Percent(percent) => get_percentage_width(layout_width, percent),
    WidthSpec::PercentMinus(percent, minus) => {
      get_percentage_width(layout_width, percent).saturating_sub(minus)
    }
  }
}

fn column_def(table: TableColumnSet, id: &str) -> Option<ColumnDef> {
  column_defs(table).iter().find(|def| def.id == id).copied()
}

fn column_defs(table: TableColumnSet) -> &'static [ColumnDef] {
  match table {
    TableColumnSet::Songs => &SONG_COLUMNS,
    TableColumnSet::AlbumTracks => &ALBUM_TRACK_COLUMNS,
    TableColumnSet::Albums => &ALBUM_COLUMNS,
    TableColumnSet::Podcasts => &PODCAST_COLUMNS,
    TableColumnSet::Episodes => &EPISODE_COLUMNS,
    TableColumnSet::RecentlyPlayed => &RECENTLY_PLAYED_COLUMNS,
  }
}

const SONG_COLUMNS: [ColumnDef; 7] = [
  liked_column(),
  index_column(),
  title_column(WidthSpec::Percent(0.3), "Title"),
  artist_column(WidthSpec::Percent(0.3)),
  album_column(WidthSpec::Percent(0.3)),
  length_column(WidthSpec::Percent(0.1), "Length"),
  year_column(),
];

const ALBUM_TRACK_COLUMNS: [ColumnDef; 7] = [
  liked_column(),
  index_column(),
  title_column(WidthSpec::PercentMinus(2.0 / 5.0, 5), "Title"),
  artist_column(WidthSpec::Percent(2.0 / 5.0)),
  album_column(WidthSpec::Percent(0.3)),
  length_column(WidthSpec::Percent(1.0 / 5.0), "Length"),
  year_column(),
];

const ALBUM_COLUMNS: [ColumnDef; 4] = [
  title_column(WidthSpec::Percent(2.0 / 5.0), "Name"),
  artist_column(WidthSpec::Percent(2.0 / 5.0)),
  ColumnDef {
    id: "date",
    header: "Release Date",
    width: WidthSpec::Percent(1.0 / 5.0),
    column_id: ColumnId::None,
    priority: 2,
  },
  liked_column(),
];

const PODCAST_COLUMNS: [ColumnDef; 2] = [
  title_column(WidthSpec::Percent(2.0 / 5.0), "Name"),
  ColumnDef {
    id: "publisher",
    header: "Publisher(s)",
    width: WidthSpec::Percent(2.0 / 5.0),
    column_id: ColumnId::None,
    priority: 1,
  },
];

const EPISODE_COLUMNS: [ColumnDef; 4] = [
  ColumnDef {
    id: "played",
    header: "",
    width: WidthSpec::Fixed(2),
    column_id: ColumnId::None,
    priority: 0,
  },
  ColumnDef {
    id: "date",
    header: "Date",
    width: WidthSpec::PercentMinus(0.5 / 5.0, 2),
    column_id: ColumnId::None,
    priority: 2,
  },
  title_column(WidthSpec::Percent(3.5 / 5.0), "Name"),
  ColumnDef {
    id: "duration",
    header: "Duration",
    width: WidthSpec::Percent(1.0 / 5.0),
    column_id: ColumnId::None,
    priority: 1,
  },
];

const RECENTLY_PLAYED_COLUMNS: [ColumnDef; 7] = [
  liked_column(),
  index_column(),
  title_column(WidthSpec::PercentMinus(2.0 / 5.0, 2), "Title"),
  artist_column(WidthSpec::Percent(2.0 / 5.0)),
  album_column(WidthSpec::Percent(0.3)),
  length_column(WidthSpec::Percent(1.0 / 5.0), "Length"),
  year_column(),
];

const fn liked_column() -> ColumnDef {
  ColumnDef {
    id: "liked",
    header: "",
    width: WidthSpec::Fixed(2),
    column_id: ColumnId::Liked,
    priority: 0,
  }
}

const fn index_column() -> ColumnDef {
  ColumnDef {
    id: "index",
    header: "#",
    width: WidthSpec::Fixed(3),
    column_id: ColumnId::None,
    priority: 0,
  }
}

const fn title_column(width: WidthSpec, header: &'static str) -> ColumnDef {
  ColumnDef {
    id: "title",
    header,
    width,
    column_id: ColumnId::Title,
    priority: 0,
  }
}

const fn artist_column(width: WidthSpec) -> ColumnDef {
  ColumnDef {
    id: "artist",
    header: "Artist",
    width,
    column_id: ColumnId::None,
    priority: 1,
  }
}

const fn album_column(width: WidthSpec) -> ColumnDef {
  ColumnDef {
    id: "album",
    header: "Album",
    width,
    column_id: ColumnId::None,
    priority: 3,
  }
}

/// The album's release year: opt-in through `tables`, in no default list.
const fn year_column() -> ColumnDef {
  ColumnDef {
    id: "year",
    header: "Year",
    width: WidthSpec::Fixed(4),
    column_id: ColumnId::None,
    priority: 4,
  }
}

const fn length_column(width: WidthSpec, header: &'static str) -> ColumnDef {
  ColumnDef {
    id: "length",
    header,
    width,
    column_id: ColumnId::None,
    priority: 2,
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn defaults_are_rendered_when_config_is_empty() {
    let columns = resolve_columns(TableColumnSet::Songs, 100, &[]);
    assert_eq!(
      columns.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
      ["liked", "title", "artist", "album", "length"]
    );
  }

  #[test]
  fn narrow_width_drops_album_before_anything_else() {
    // liked(2) + title(6) + artist(6) + length(6) fits in 25; adding album's
    // own 6-column minimum does not, so album (the highest-priority / least
    // essential column) is the first one dropped.
    let columns = resolve_columns(TableColumnSet::Songs, 25, &[]);
    assert_eq!(
      columns.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
      ["liked", "title", "artist", "length"]
    );
  }

  #[test]
  fn very_narrow_width_drops_album_and_length_but_keeps_artist() {
    let columns = resolve_columns(TableColumnSet::Songs, 19, &[]);
    assert_eq!(
      columns.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
      ["liked", "title", "artist"]
    );
  }

  #[test]
  fn title_and_liked_are_never_dropped() {
    let columns = resolve_columns(TableColumnSet::Songs, 1, &[]);
    assert_eq!(
      columns.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
      ["liked", "title"]
    );
  }

  #[test]
  fn album_tracks_drops_length_before_artist_on_a_narrow_terminal() {
    let columns = resolve_columns(TableColumnSet::AlbumTracks, 22, &[]);
    assert_eq!(
      columns.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
      ["liked", "index", "title", "artist"]
    );
  }

  #[test]
  fn configured_columns_are_never_auto_dropped() {
    // Explicit user configuration always wins, even if it does not fit: the
    // narrow-terminal dropping only shapes the built-in defaults.
    let configured = vec![
      ColumnSpec {
        id: "title".to_string(),
        ..Default::default()
      },
      ColumnSpec {
        id: "artist".to_string(),
        ..Default::default()
      },
      ColumnSpec {
        id: "album".to_string(),
        ..Default::default()
      },
    ];
    let columns = resolve_columns(TableColumnSet::Songs, 1, &configured);
    assert_eq!(
      columns.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
      ["title", "artist", "album"]
    );
  }

  #[test]
  fn the_year_column_is_in_no_default_column_list() {
    for table in [
      TableColumnSet::Songs,
      TableColumnSet::AlbumTracks,
      TableColumnSet::RecentlyPlayed,
    ] {
      let columns = resolve_columns(table, 100, &[]);
      assert!(columns.iter().all(|c| c.id != "year"));
    }
  }

  #[test]
  fn song_tables_accept_a_configured_year_column() {
    let year = ColumnSpec {
      id: "year".to_string(),
      ..Default::default()
    };
    for (table, name) in [
      (TableColumnSet::Songs, "songs"),
      (TableColumnSet::AlbumTracks, "album_tracks"),
      (TableColumnSet::RecentlyPlayed, "recently_played"),
    ] {
      assert!(crate::core::user_config::valid_column_ids(name).contains(&"year"));
      let columns = resolve_columns(table, 100, std::slice::from_ref(&year));
      assert_eq!(columns.len(), 1, "{name}");
      assert_eq!(columns[0].header, "Year");
      assert_eq!(columns[0].width, 4);
    }
  }

  #[test]
  fn configured_columns_can_reorder_and_override_headers() {
    let columns = resolve_columns(
      TableColumnSet::Songs,
      100,
      &[
        ColumnSpec {
          id: "artist".to_string(),
          header: Some("Band".to_string()),
          width_percent: Some(30.0),
          width: None,
        },
        ColumnSpec {
          id: "title".to_string(),
          header: None,
          width_percent: None,
          width: Some(40),
        },
      ],
    );
    assert_eq!(columns[0].id, "artist");
    assert_eq!(columns[0].header, "Band");
    assert_eq!(columns[0].width, 29);
    assert_eq!(columns[1].id, "title");
    assert_eq!(columns[1].width, 40);
    assert_eq!(columns[1].column_id, ColumnId::Title);
  }
}
