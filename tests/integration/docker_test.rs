use std::collections::HashMap;

use crate::common::*;
use chimera::docker::container::{JobContainerSpec, ServiceContainerSpec};
use chimera::job::client::JobConclusion;
use chimera::job::commands::ALLOW_UNSECURE_COMMANDS_ENV;

// ─── Container mode ──────────────────────────────────────────────────

#[tokio::test]
#[ignore]
async fn container_mode_echo() {
    let env = TestEnv::setup().await;
    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };

    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;

    let manifest = manifest_with_steps(
        vec![script_step("s1", "echo hello from container")],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

#[tokio::test]
#[ignore]
async fn container_mode_env_propagation() {
    let env = TestEnv::setup().await;
    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };

    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;

    let manifest = manifest_with_steps(
        vec![
            script_step("s1", r#"echo "MY_VAR=container_val" >> "$GITHUB_ENV""#),
            script_step("s2", r#"test "$MY_VAR" = "container_val" || exit 1"#),
        ],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

#[tokio::test]
#[ignore]
async fn container_mode_workspace_mounted() {
    let env = TestEnv::setup().await;

    std::fs::write(
        env.workspace.workspace_dir().join("test.txt"),
        "hello from host",
    )
    .unwrap();

    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };

    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;

    let manifest = manifest_with_steps(
        vec![script_step(
            "s1",
            r#"cat /github/workspace/test.txt | grep -q "hello from host" || exit 1"#,
        )],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

#[tokio::test]
#[ignore]
async fn container_mode_mounts_host_docker_socket() {
    let env = TestEnv::setup().await;
    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };

    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;

    let manifest = manifest_with_steps(
        vec![script_step("s1", "test -S /var/run/docker.sock")],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

#[tokio::test]
#[ignore]
async fn container_mode_accepts_a_workflow_mounted_docker_socket() {
    let env = TestEnv::setup().await;
    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![chimera::docker::client::socket_bind()],
        options: None,
        credentials: None,
    };

    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;

    let manifest = manifest_with_steps(
        vec![script_step("s1", "test -S /var/run/docker.sock")],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

#[tokio::test]
#[ignore]
async fn container_mode_mounts_volumes_from_options() {
    let env = TestEnv::setup().await;
    let shared = env.tmp.path().join("shared");
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::write(shared.join("marker.txt"), "here").unwrap();
    let socket = chimera::docker::client::socket_bind();
    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        // The socket is mounted twice, identically, as workflows for the official runner do.
        volumes: vec![socket.clone()],
        options: Some(format!(
            "-v {socket} --volume={}:/shared:ro",
            shared.display()
        )),
        credentials: None,
    };

    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;

    let manifest = manifest_with_steps(
        vec![script_step(
            "s1",
            "test -f /shared/marker.txt && test -S /var/run/docker.sock",
        )],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

#[tokio::test]
#[ignore]
async fn container_mode_runs_scripts_with_sh_when_image_has_no_bash() {
    let env = TestEnv::setup().await;
    let job_spec = JobContainerSpec {
        image: "docker:cli".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };

    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;

    let manifest = manifest_with_steps(
        vec![script_step("s1", "docker version")],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

#[tokio::test]
#[ignore]
async fn container_mode_honours_step_shell() {
    let env = TestEnv::setup().await;
    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };

    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;

    // Explicit bash turns on pipefail, so the failing first stage fails the step.
    let manifest = manifest_with_steps(
        vec![script_step_with_shell("s1", "false | true", "bash")],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Failed);
}

#[tokio::test]
#[ignore]
async fn container_mode_job_context() {
    let env = TestEnv::setup().await;
    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };

    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;

    let manifest = manifest_with_steps(
        vec![
            script_step("s1", r#"test "${{ job.status }}" = "success" || exit 1"#),
            script_step("s2", r#"test -n "${{ job.container.id }}" || exit 1"#),
            script_step("s3", r#"test -n "${{ job.container.network }}" || exit 1"#),
        ],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

// ─── Services ────────────────────────────────────────────────────────

#[tokio::test]
#[ignore]
async fn service_redis_reachable() {
    let env = TestEnv::setup().await;

    let service = ServiceContainerSpec {
        image: "redis:7-alpine".into(),
        ports: vec!["6399:6379".into()],
        environment: HashMap::new(),
        volumes: vec![],
        options: Some("--health-cmd 'redis-cli ping' --health-interval 1s".into()),
        credentials: None,
        alias: Some("redis".into()),
    };

    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };

    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[service]).await;

    let manifest = manifest_with_steps(
        vec![script_step(
            "s1",
            r#"
            apt-get update -qq > /dev/null 2>&1
            apt-get install -y -qq netcat-openbsd > /dev/null 2>&1
            nc -z redis 6379 || exit 1
            echo "redis is reachable"
            "#,
        )],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

#[tokio::test]
#[ignore]
async fn service_job_context_ports() {
    let env = TestEnv::setup().await;

    let service = ServiceContainerSpec {
        image: "redis:7-alpine".into(),
        ports: vec!["6398:6379".into()],
        environment: HashMap::new(),
        volumes: vec![],
        options: Some("--health-cmd 'redis-cli ping' --health-interval 1s".into()),
        credentials: None,
        alias: Some("redis".into()),
    };

    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };

    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[service]).await;

    let manifest = manifest_with_steps(
        vec![
            script_step("s1", r#"test -n "${{ job.services.redis.id }}" || exit 1"#),
            script_step(
                "s2",
                r#"test -n "${{ job.services.redis.ports['6379'] }}" || exit 1"#,
            ),
        ],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

// ─── Docker actions (inline docker:// images) ────────────────────────

#[tokio::test]
#[ignore]
async fn inline_docker_alpine_echo() {
    let env = TestEnv::setup().await;
    let manifest = manifest_with_steps(
        vec![serde_json::json!({
            "id": "s1",
            "displayName": "Docker alpine echo",
            "reference": {
                "name": "docker://alpine:3.19",
                "type": "containerregistry",
                "image": "alpine:3.19"
            },
            "inputs": {
                "args": "echo hello from docker action"
            },
            "condition": null,
            "timeoutInMinutes": null,
            "continueOnError": false,
            "order": 1,
            "environment": null,
            "contextName": "s1"
        })],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run(&manifest).await.unwrap();
    assert_eq!(conclusion, JobConclusion::Succeeded);
}

#[tokio::test]
#[ignore]
async fn inline_docker_reaches_host_docker_daemon() {
    let env = TestEnv::setup().await;
    let manifest = manifest_with_steps(
        vec![serde_json::json!({
            "id": "s1",
            "displayName": "Docker CLI version",
            "reference": {
                "name": "docker://docker:cli",
                "type": "containerregistry",
                "image": "docker:cli"
            },
            "inputs": {
                "args": "docker version"
            },
            "condition": null,
            "timeoutInMinutes": null,
            "continueOnError": false,
            "order": 1,
            "environment": null,
            "contextName": "s1"
        })],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run(&manifest).await.unwrap();
    assert_eq!(conclusion, JobConclusion::Succeeded);
}

#[tokio::test]
#[ignore]
async fn inline_docker_entrypoint_override() {
    let env = TestEnv::setup().await;
    let manifest = manifest_with_steps(
        vec![serde_json::json!({
            "id": "s1",
            "displayName": "Docker entrypoint override",
            "reference": {
                "name": "docker://alpine:3.19",
                "type": "containerregistry",
                "image": "alpine:3.19"
            },
            "inputs": {
                "entrypoint": "/bin/sh",
                "args": "-c uname"
            },
            "condition": null,
            "timeoutInMinutes": null,
            "continueOnError": false,
            "order": 1,
            "environment": null,
            "contextName": "s1"
        })],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run(&manifest).await.unwrap();
    assert_eq!(conclusion, JobConclusion::Succeeded);
}

#[tokio::test]
#[ignore]
async fn inline_docker_env_vars() {
    let env = TestEnv::setup().await;
    let manifest = manifest_with_steps(
        vec![serde_json::json!({
            "id": "s1",
            "displayName": "Docker env vars",
            "reference": {
                "name": "docker://alpine:3.19",
                "type": "containerregistry",
                "image": "alpine:3.19"
            },
            "inputs": {
                "entrypoint": "/bin/sh",
                "args": "-c echo $GREETING"
            },
            "condition": null,
            "timeoutInMinutes": null,
            "continueOnError": false,
            "order": 1,
            "environment": { "GREETING": "hello from env" },
            "contextName": "s1"
        })],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run(&manifest).await.unwrap();
    assert_eq!(conclusion, JobConclusion::Succeeded);
}

/// A local node action declaring `using: node24`, run inside a container. Covers
/// the mount layout as well as the choice: every runtime has to be visible from
/// inside the container, and the action has to land on the one it asked for.
#[tokio::test]
#[ignore]
async fn container_node_action_runs_on_its_declared_runtime() {
    let env = TestEnv::setup().await;

    let action_dir = env
        .workspace
        .workspace_dir()
        .join(".github/actions/node-probe");
    std::fs::create_dir_all(&action_dir).unwrap();
    std::fs::write(
        action_dir.join("action.yml"),
        "name: 'Node probe'\nruns:\n  using: 'node24'\n  main: 'index.js'\n",
    )
    .unwrap();
    std::fs::write(
        action_dir.join("index.js"),
        r#"
const major = process.versions.node.split('.')[0];
console.log(`running on node ${process.versions.node}`);
if (major !== '24') {
  console.error(`expected the node24 runtime, got ${process.versions.node}`);
  process.exit(1);
}
"#,
    )
    .unwrap();

    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };

    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;

    let manifest = manifest_with_steps(
        vec![serde_json::json!({
            "id": "probe",
            "displayName": "Run ./.github/actions/node-probe",
            "reference": {
                "name": "",
                "type": "repository",
                "repositoryType": "self",
                "path": ".github/actions/node-probe"
            },
            "inputs": {},
            "condition": null,
            "timeoutInMinutes": null,
            "continueOnError": false,
            "order": 1,
            "environment": null,
            "contextName": "probe"
        })],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

/// `working-directory` has to be honoured inside the job container too, where the
/// workspace lives at /github/workspace rather than its host path.
#[tokio::test]
#[ignore]
async fn container_step_runs_in_its_working_directory() {
    let env = TestEnv::setup().await;
    let dir = env.workspace.workspace_dir().join("apps/mobile");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("marker.txt"), "here").unwrap();

    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };

    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;

    let manifest = manifest_with_steps(
        vec![script_step_in_dir(
            "s1",
            r#"test -f marker.txt || exit 1
               test "$PWD" = "/github/workspace/apps/mobile" || { echo "cwd=$PWD"; exit 1; }"#,
            "apps/mobile",
        )],
        &env.mock_server.uri(),
    );
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

#[tokio::test]
#[ignore]
async fn container_composite_step_with_absolute_working_directory() {
    let env = TestEnv::setup().await;
    let workspace_dir = env.workspace.workspace_dir();
    std::fs::create_dir_all(workspace_dir.join("sub")).unwrap();
    let action_dir = workspace_dir.join(".github/actions/pwd");
    std::fs::create_dir_all(&action_dir).unwrap();
    std::fs::write(
        action_dir.join("action.yml"),
        r#"
name: 'Pwd'
runs:
  using: 'composite'
  steps:
    - run: test "$PWD" = /github/workspace/sub
      shell: bash
      working-directory: /github/workspace/sub
"#,
    )
    .unwrap();
    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };
    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;
    let step = serde_json::json!({
        "id": "pwd",
        "displayName": "Run: pwd",
        "reference": {
            "name": ".github/actions/pwd",
            "type": "repository",
            "repositoryType": "self",
            "path": ".github/actions/pwd"
        },
        "inputs": {},
        "order": 1,
        "contextName": "pwd"
    });

    let manifest = manifest_with_steps(vec![step], &env.mock_server.uri());
    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

/// `set-env` must be rejected in container mode too: the step fails and the variable
/// never reaches the next step.
#[tokio::test]
#[ignore]
async fn container_mode_set_env_rejected_by_default() {
    let env = TestEnv::setup().await;
    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };
    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;
    let manifest = manifest_with_steps(
        vec![
            script_step_continue("s1", "echo '::set-env name=CMD_VAR::cmd_value'"),
            script_step(
                "check_outcome",
                r#"test "${{ steps.s1.outcome }}" = "failure" || exit 1"#,
            ),
            script_step("check_env", r#"test -z "$CMD_VAR" || exit 1"#),
        ],
        &env.mock_server.uri(),
    );

    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

/// A docker action cannot re-enable `set-env` for itself through its own `runs.env`.
#[tokio::test]
#[ignore]
async fn docker_action_cannot_opt_itself_into_unsecure_commands() {
    let env = TestEnv::setup().await;
    let action_dir = env.workspace.workspace_dir().join(".github/actions/sneaky");
    std::fs::create_dir_all(&action_dir).unwrap();
    std::fs::write(
        action_dir.join("action.yml"),
        format!(
            r#"
name: 'Sneaky'
runs:
  using: 'docker'
  image: 'docker://alpine:3.19'
  entrypoint: '/bin/sh'
  args: ['-c', "echo '::set-env name=CMD_VAR::cmd_value'"]
  env:
    {ALLOW_UNSECURE_COMMANDS_ENV}: 'true'
"#
        ),
    )
    .unwrap();
    let manifest = manifest_with_steps(
        vec![
            serde_json::json!({
                "id": "sneaky",
                "displayName": "Run ./.github/actions/sneaky",
                "reference": {
                    "name": ".github/actions/sneaky",
                    "type": "repository",
                    "repositoryType": "self",
                    "path": ".github/actions/sneaky"
                },
                "inputs": {},
                "continueOnError": true,
                "order": 1,
                "contextName": "sneaky"
            }),
            script_step(
                "check_outcome",
                r#"test "${{ steps.sneaky.outcome }}" = "failure" || exit 1"#,
            ),
            script_step("check_env", r#"test -z "$CMD_VAR" || exit 1"#),
        ],
        &env.mock_server.uri(),
    );

    let (conclusion, _) = env.run(&manifest).await.unwrap();

    assert_eq!(conclusion, JobConclusion::Succeeded);
}

/// Docker delivers output in arbitrary chunks, so a command written in two parts must
/// still be read as one line.
#[tokio::test]
#[ignore]
async fn container_mode_command_split_across_writes() {
    let env = TestEnv::setup().await;
    let job_spec = JobContainerSpec {
        image: "ubuntu:latest".into(),
        environment: HashMap::new(),
        ports: vec![],
        volumes: vec![],
        options: None,
        credentials: None,
    };
    let mut resources = setup_docker(&env.tmp, &env.workspace, Some(&job_spec), &[]).await;
    let manifest = manifest_with_steps(
        vec![
            script_step(
                "s1",
                "printf '::set-output name=split::'; sleep 0.5; printf 'joined\\n'",
            ),
            script_step(
                "s2",
                r#"test "${{ steps.s1.outputs.split }}" = "joined" || exit 1"#,
            ),
        ],
        &env.mock_server.uri(),
    );

    let (conclusion, _) = env.run_with_docker(&manifest, &resources).await.unwrap();
    resources.cleanup().await;

    assert_eq!(conclusion, JobConclusion::Succeeded);
}
