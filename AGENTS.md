# FrankenPeople

Build useful, inspectable people for motion, contact and clothing. Start with the README and use the design plan for the long view. The open issues describe implementation and qualification separately.

- Preserve concurrent work. Never delete files or directories without the owner's explicit command. Avoid destructive Git operations, stashing and branch churn. Keep changes on main. Leave sibling checkouts untouched.
- Use safe Rust 2024, forbid unsafe code in every crate. Use Asupersync for native task lifetimes and cancellation, FrankenSQLite for local persistence. Keep numerical kernels synchronous, ordered and independent of a wall clock. Document new dependencies and keep Cargo.lock tracked.
- Metres, kilograms, seconds and radians internally unless a name explicitly provides units. Body space is right-handed, +X anatomical left, −Y anterior, +Z up. Preserve provenance, pose frame, contact site and uncertainty at every handoff.
- An animation bone is a transform. Only call it an anatomical structure after establishing correspondence. Keep surface, contact, dynamic and injury qualifications separate. Never turn a solver limit, clipped value or missing measurement into an injury verdict or an assurance of safety.
- Only commit documented, redistributable derived basis and atlas assets with verified licenses. Keep raw inputs, scans, private wearer files and downloaded media outside Git. Use synthetic inputs. Keep examples non-identifying and covered. Keep access to body data explicit and local.
- Track work through br with --json. Check ready work and its prerequisites, update status as work proceeds, require acceptance evidence to close and run br sync --flush-only --json before staging the durable export. Use bv only with --robot-*.
- Run cargo fmt --all --check, workspace tests and Clippy with warnings denied, plus the affected model and CLI paths. Use RCH on managed hosts. Missing assets or worker refusal leave that run unverified. Inspect visual results as well as terminal output. Scan changes with ubs and git diff --check. Commit explicit paths. Never change a reference or tolerance merely to pass.
