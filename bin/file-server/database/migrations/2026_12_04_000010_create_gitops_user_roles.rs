use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema().create("file_server_user_roles", |table| {
        table.foreign_id("user_id").constrained().cascade_on_delete();
        table.string("role_claim");
        table.string("role");
        table.unique(["user_id", "role_claim", "role"]);
    }).await
}
