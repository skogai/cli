#!/usr/bin/env bats
# Tests for modules/skogai-config

load helper

setup() {
    modules_setup
}

@test "skogai-config parses cleanly with argc and passes shellcheck" {
    run argc --argc-export "$MODULES_DIR/skogai-config"
    [[ $status -eq 0 ]]
    if command -v shellcheck >/dev/null 2>&1; then
        run shellcheck "$MODULES_DIR/skogai-config"
        [[ $status -eq 0 ]]
    fi
}

@test "config ls discovers settings from both single-file and folder modules" {
    make_file_module "$LOCAL/commands" alpha
    make_folder_module "$LOCAL/commands" beta

    run run_config ls
    [[ $status -eq 0 ]]
    [[ $output == *"SKOGAI_ALPHA_MODE"* ]]
    [[ $output == *"SKOGAI_BETA_LEVEL"* ]]

    run run_config ls --json
    [[ $status -eq 0 ]]
    jq -e 'map(.key) | index("SKOGAI_ALPHA_MODE") != null and index("SKOGAI_BETA_LEVEL") != null' <<<"$output"

    run run_config ls beta --json
    [[ $status -eq 0 ]]
    jq -e 'length == 1 and .[0].key == "SKOGAI_BETA_LEVEL" and .[0].source == "default" and .[0].value == "info"' <<<"$output"
}

@test "config get/set/unset follows precedence: env > local > config > system > default" {
    make_file_module "$LOCAL/commands" alpha

    run run_config get SKOGAI_ALPHA_MODE --show-origin
    [[ $status -eq 0 && $output == $'default\tfast' ]]

    run run_config set --layer system SKOGAI_ALPHA_MODE=slow
    [[ $status -eq 0 ]]
    run run_config get SKOGAI_ALPHA_MODE --show-origin
    [[ $status -eq 0 && $output == $'system\tslow' ]]

    run run_config set --layer config SKOGAI_ALPHA_MODE=fast
    [[ $status -eq 0 ]]
    run run_config get SKOGAI_ALPHA_MODE --show-origin
    [[ $status -eq 0 && $output == $'config\tfast' ]]

    run run_config set --layer local SKOGAI_ALPHA_MODE=slow
    [[ $status -eq 0 ]]
    run run_config get SKOGAI_ALPHA_MODE --show-origin
    [[ $status -eq 0 && $output == $'local\tslow' ]]

    SKOGAI_ALPHA_MODE=fast run run_config get SKOGAI_ALPHA_MODE --show-origin
    [[ $status -eq 0 && $output == $'env\tfast' ]]

    run run_config unset --layer local SKOGAI_ALPHA_MODE
    [[ $status -eq 0 ]]
    run run_config get SKOGAI_ALPHA_MODE --show-origin
    [[ $status -eq 0 && $output == $'config\tfast' ]]
}

@test "config set validates choices, unknown keys, and supports --dry-run" {
    make_file_module "$LOCAL/commands" alpha

    run run_config set SKOGAI_ALPHA_MODE=invalid
    [[ $status -eq 2 && $output == *"fast, slow"* && ! -e $LOCAL/skogai.env ]]

    run run_config set SKOGAI_ALPHA_NOPE=1
    [[ $status -eq 2 && $output == *"no module declares"* ]]

    run run_config set --dry-run SKOGAI_ALPHA_MODE=slow
    [[ $status -eq 0 && $output == "SKOGAI_ALPHA_MODE=slow" && ! -e $LOCAL/skogai.env ]]
}

@test "config set preserves comments and unrelated lines in skogai.env" {
    make_file_module "$LOCAL/commands" alpha
    printf '# keep me\nSKOGAI_OTHER_VAL=42\nSKOGAI_ALPHA_MODE=slow\n' >"$LOCAL/skogai.env"

    run run_config set SKOGAI_ALPHA_MODE=fast
    [[ $status -eq 0 ]]
    [[ $(<"$LOCAL/skogai.env") == $'# keep me\nSKOGAI_OTHER_VAL=42\nSKOGAI_ALPHA_MODE=fast' ]]
}

@test "config files and env report layer files and shell exports" {
    make_file_module "$LOCAL/commands" alpha
    run run_config set SKOGAI_ALPHA_MODE=slow
    [[ $status -eq 0 ]]

    run run_config files
    [[ $status -eq 0 ]]
    [[ $output == *"local"*"present"*"$LOCAL/skogai.env"* ]]
    [[ $output == *"config"*"missing"* ]]

    run run_config env alpha
    [[ $status -eq 0 ]]
    [[ $output == *"export SKOGAI_ALPHA_MODE=slow"* ]]
}
