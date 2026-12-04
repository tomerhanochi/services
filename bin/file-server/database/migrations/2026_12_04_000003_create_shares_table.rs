use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema().create("shares", |table| {
        table.id();
        table.foreign_id("user_id").constrained().cascade_on_delete();
        table.string("token_hash").unique();
        table.text("path");
        table.big_integer("expires_at_unix").nullable();
        table.timestamps();
    }).await
}
