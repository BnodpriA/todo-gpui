# Todo GPUI

A desktop todo application built with **Rust** and **GPUI**, styled with a
**shadcn/ui-inspired** design system. I created this project as
experiment to test GPUI and explore building polished, component-driven
desktop interfaces in Rust.

## Features

- **Dashboard** – at-a-glance stats for total, active, completed, and overdue
  todos, plus a progress overview and upcoming tasks.
- **Todos** – create, edit, filter, search, prioritize, and complete tasks with
  optional due dates and notes.
- **Completed** – review everything you have finished and clear completed
  tasks in one action.
- **Settings** – switch between light and dark themes and manage local data.
- **Local-first storage** – todos and settings are persisted in a local SQLite
  database via `rusqlite` (bundled).
- **Theme persistence** – your appearance preference is stored alongside your
  data.
- **shadcn-inspired UI** – built with `gpui-kit` components, icons, cards,
  badges, inputs, and a collapsible sidebar.

## Tech Stack

| Layer | Technology |
| --- | --- |
| Language | Rust (edition 2024) |
| UI framework | GPUI / `gpui-kit` |
| Database | SQLite via `rusqlite` (bundled) |
| Paths | `directories` |
| Error handling | `anyhow` |

## Architecture

The application follows a small, modular structure:

```mermaid
flowchart TD
    A["main.rs<br/>Application entry & window setup"] --> B["app.rs<br/>TodoApp state, actions & layout"]
    B --> C["pages/mod.rs"]
    C --> D["pages/dashboard.rs"]
    C --> E["pages/todos.rs"]
    C --> F["pages/settings.rs"]
    B --> G["ui.rs<br/>Shared cards, labels & pills"]
    B --> H["model.rs<br/>Todo, Priority, Stats, filters"]
    B --> I["db.rs<br/>SQLite Store & schema"]
    I --> H
```

### Data Flow

```mermaid
sequenceDiagram
    actor User
    participant UI as GPUI Views
    participant App as TodoApp
    participant Store as Store (SQLite)

    User->>UI: Add / edit / complete a todo
    UI->>App: Dispatch event
    App->>App: Validate draft (model)
    App->>Store: write transaction
    Store-->>App: Updated rows
    App->>Store: load todos & stats
    Store-->>App: Todo list + Stats
    App-->>UI: Re-render pages & sidebar
    UI-->>User: Updated dashboard and lists
```

### Database Schema

```mermaid
erDiagram
    TODOS {
        INTEGER id PK
        TEXT title
        TEXT notes
        TEXT priority
        INTEGER completed
        TEXT due_date
        TEXT created_at
        TEXT updated_at
    }
    SETTINGS {
        TEXT key PK
        TEXT value
    }
```

## Getting Started

### Prerequisites

- Rust toolchain with support for **edition 2024**
- A Linux desktop environment with the system libraries required by GPUI

### Run

```bash
cargo run
```

### Test

```bash
cargo test
```

## Configuration

By default, the SQLite database is stored in your platform's application data
directory under `todo-gpui/todo.db`. You can override the location with an
environment variable:

```bash
TODO_GPUI_DB=/path/to/todo.db cargo run
```

## Project Structure

```text
todo-gpui/
├── src/
│   ├── main.rs          # Entry point and window configuration
│   ├── app.rs           # TodoApp state, actions, sidebar & topbar
│   ├── model.rs         # Domain types and validation helpers
│   ├── db.rs            # SQLite schema, queries, and persistence
│   ├── ui.rs            # Shared shadcn-inspired UI primitives
│   └── pages/
│       ├── mod.rs
│       ├── dashboard.rs # Statistics and overview
│       ├── todos.rs     # Todo form, filters, and list
│       └── settings.rs  # Appearance and data management
├── Cargo.toml
├── Cargo.lock
├── .gitignore
└── README.md
```

## Author

**Bunny** — created this project to experiment with GPUI and a shadcn-like
design system in Rust.

## License

This project is provided for learning and experimentation.
