# Upgrade avi README Screenshots with Live Annotation & Drawing Mode Engineering Standards

## Next.js App Router SSR & Layered Services (architecture)

Server-first RSC prefetching with HydrationBoundary and strict Axios -> Service -> Repository layers.

- Route every client HTTP call through Axios -> client service -> TanStack Query hooks.
- Route every server mutation and query through service -> repository -> Prisma.
- Never call native fetch() inside UI components.

Required Packages / Skills: `next`, `@tanstack/react-query`, `axios`

---

## ReUI base-nova & Pure-Black Dark Mode (ui)

Vanilla shadcn/ui base-nova and ReUI Frame, DataGrid, Filters, and semantic state tokens on #000000 dark mode.

- Wrap theme tokens in @layer base with #000000 dark background and #0a0a0a elevated surfaces.
- Use ReUI Frame, DataGrid, Filters, Badge, and Alert without ad-hoc height or border overrides.
- Never write code comments or em dashes.

Required Packages / Skills: `shadcn`, `@base-ui/react`, `next-themes`, `@tanstack/react-table`

---

## React Hook Form + Zod Validation (forms)

Enter-submittable noValidate forms using FieldGroup, Field, FieldError, and adaptive Combobox thresholds.

- Put noValidate on every form with React Hook Form and zodResolver.
- Pressing Enter submits single-step forms and validates/advances multi-step wizards.
- Use Select only under 10 static options and searchable Combobox for 10+ options.

Required Packages / Skills: `react-hook-form`, `@hookform/resolvers`, `zod`

---

## Prisma UUID Schema & Zero Seed Onboarding (data)

Immutable UUID foreign keys across Prisma models with dynamic /setup initialization and zero seed data.

- Use UUID @id and @relation foreign keys across all tables.
- Never create hardcoded accounts or demo seed scripts; initialize environments via /setup.

Required Packages / Skills: `prisma`, `@prisma/client`, `next-auth`

---

## Durable Workflow v5 & Low-RAM RPi PM2 (workflow)

Crash-safe multi-step pipelines with workflow SDK local world and bounded V8 heap under PM2.

- Orchestrate multi-step jobs with 'use workflow' and 'use step' from workflow.
- Configure ecosystem.config.cjs with bounded max-old-space-size and MALLOC_ARENA_MAX=2 on arm64 Linux.

Required Packages / Skills: `workflow`, `@workflow/next`, `@tanstack/ai`

---

## Vite, Vitest & Formatting Quality Gate (workflow)

Ensures fast Vite builds, automated Vitest coverage for core logic, and consistent Prettier formatting.

- Write Vitest unit tests for pure utilities, markdown/syntax helpers, and state reducers.
- Run TypeScript typechecking (tsc --noEmit) and Vitest before building Tauri bundles.
- Format all TS, TSX, and CSS files with Prettier to keep diffs clean and predictable.

Required Packages / Skills: `vite`, `vitest`, `@vitejs/plugin-react`, `@tailwindcss/vite`, `tailwindcss`, `prettier`

---

## Strict TypeScript & Modular React TSX (ui)

Enforces clean, strictly typed React TSX components with safe lifecycle cleanup and composable Tailwind styling.

- Keep TypeScript strict mode enabled and avoid any; define explicit prop interfaces for every component.
- Keep TSX components small and single-responsibility, extracting stateful logic and IPC calls into custom hooks.
- Always unsubscribe Tauri event listeners and unregister global shortcuts inside useEffect cleanup functions.
- Compose conditional Tailwind classes with clsx and tailwind-merge rather than raw string concatenation.

Required Packages / Skills: `react`, `react-dom`, `typescript`, `clsx`, `tailwind-merge`, `lucide-react`, `motion`

---

## Tauri Rust Backend Hygiene & Typed IPC (architecture)

Enforces idiomatic, panic-free Rust command handlers and strictly typed Tauri IPC boundaries.

- Return structured Result types serialized with serde instead of calling unwrap() or expect() in Tauri command handlers.
- Organize Rust backend logic into focused modules (commands, state, services) rather than crowding main.rs or lib.rs.
- Wrap all @tauri-apps/api invoke calls in typed TypeScript client helpers so frontend and Rust payloads stay in sync.
- Scope Tauri plugin permissions (dialog, global-shortcut) to the minimum required capabilities.

Required Packages / Skills: `@tauri-apps/api`, `@tauri-apps/cli`, `@tauri-apps/plugin-dialog`, `@tauri-apps/plugin-global-shortcut`
