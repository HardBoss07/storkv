use storkv_server::FileConfig;

fn backup_command() -> clap::Command {
    clap::Command::new("storkvd")
        .arg(
            clap::Arg::new("role")
                .long("role")
                .default_value("standalone"),
        )
        .arg(
            clap::Arg::new("strict_admin")
                .long("strict_admin")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            clap::Arg::new("backup_interval_secs")
                .long("backup_interval_secs")
                .default_value("3600")
                .value_parser(clap::value_parser!(u64)),
        )
        .arg(
            clap::Arg::new("backup_retention")
                .long("backup_retention")
                .default_value("7")
                .value_parser(clap::value_parser!(usize)),
        )
        .arg(
            clap::Arg::new("backup_pipe_args")
                .long("backup_pipe_arg")
                .value_delimiter(',')
                .action(clap::ArgAction::Append),
        )
}

#[test]
fn file_values_lose_to_command_line() {
    let file = FileConfig::parse("listen = \"0.0.0.0:9000\"\nstrict_admin = true\n")
        .expect("parse config");
    let command = clap::Command::new("storkvd")
        .arg(
            clap::Arg::new("listen")
                .long("listen")
                .default_value("127.0.0.1:7878"),
        )
        .arg(
            clap::Arg::new("strict_admin")
                .long("strict_admin")
                .action(clap::ArgAction::SetTrue),
        );

    let defaults = file.apply_to(command.clone()).get_matches_from(["storkvd"]);
    assert_eq!(
        defaults.get_one::<String>("listen").map(String::as_str),
        Some("0.0.0.0:9000")
    );
    assert!(defaults.get_flag("strict_admin"));

    let cli = file
        .apply_to(command)
        .get_matches_from(["storkvd", "--listen", "127.0.0.1:9999"]);
    assert_eq!(
        cli.get_one::<String>("listen").map(String::as_str),
        Some("127.0.0.1:9999")
    );
}

#[test]
fn file_values_override_built_in_defaults() {
    let file = FileConfig::parse(
        r#"
        role = "primary"
        strict_admin = true
        backup_interval_secs = 42
        backup_retention = 3
        backup_pipe_args = ["--bucket", "prod"]
    "#,
    )
    .expect("parse config");
    let matches = file
        .apply_to(backup_command())
        .get_matches_from(["storkvd"]);

    assert_eq!(
        matches.get_one::<String>("role").map(String::as_str),
        Some("primary")
    );
    assert!(matches.get_flag("strict_admin"));
    assert_eq!(matches.get_one::<u64>("backup_interval_secs"), Some(&42));
    assert_eq!(matches.get_one::<usize>("backup_retention"), Some(&3));
    let pipe_args: Vec<&String> = matches
        .get_many::<String>("backup_pipe_args")
        .expect("pipe arguments")
        .collect();
    assert_eq!(pipe_args, ["--bucket", "prod"]);
}

#[test]
fn empty_pipe_arguments_stay_empty() {
    let file = FileConfig::parse("backup_pipe_args = []").expect("parse config");
    let matches = file
        .apply_to(backup_command())
        .get_matches_from(["storkvd"]);
    assert!(
        matches.get_many::<String>("backup_pipe_args").is_none(),
        "an empty array must not create an empty argument"
    );
}
