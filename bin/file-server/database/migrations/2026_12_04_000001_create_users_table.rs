use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("issuer");
            table.string("subject");
            table.string("name");
            table.string("email").nullable();
            table.timestamps();
            table.unique(["issuer", "subject"]);
        })
        .await?;

    tx.schema()
        .create("user_mount_access", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("mount_name");
            table.boolean("can_browse").default(false);
            table.boolean("can_download").default(false);
            table.boolean("can_write").default(false);
            table.boolean("can_share").default(false);
            table.unique(["user_id", "mount_name"]);
            table.timestamps();
        })
        .await
}
