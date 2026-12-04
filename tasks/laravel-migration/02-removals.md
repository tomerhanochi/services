# Remove unwanted features
Status: complete
Remove sharing, storage-usage reporting and file workflows, including UI, routes, authorization, migrations for previously applied schemas, tests and docs.


Implementation notes:

- Removed share routes, handlers, policies, grants, UI controls, and public link dialogs.
- Removed storage usage endpoint, scan/cache logic, UI widget, and tests.
- Removed configured process workflows, execute grants, UI controls, and tests.
- Added a forward migration that drops the legacy `shares` table and `can_share` / `can_execute` columns. Historical migrations remain unchanged so recorded migration histories stay valid.
- Removed removed-feature details from the README and environment example.
