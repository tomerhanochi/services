# Remove unwanted features
Status: complete
Remove sharing, storage-usage reporting and file workflows, including UI, routes, authorization, database schema, tests and docs.


Implementation notes:

- Removed share routes, handlers, policies, grants, UI controls, and public link dialogs.
- Removed storage usage endpoint, scan/cache logic, UI widget, and tests.
- Removed configured process workflows, execute grants, UI controls, and tests.
- Consolidated the initial database schema; removed sharing and workflow tables and columns from the initial migration.
- Removed removed-feature details from the README and environment example.
