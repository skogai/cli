# What a command may change, read from `argc --argc-export`.

def effect_rank: {read: 0, write: 1, destructive: 2}[.] // -1;

# Give every command an effect: its own, else its script's, else the worst of its commands when
# it does nothing by itself. One command that says nothing makes the group unknown (null), unless
# another is already destructive: an unknown effect is not a safe one.
def with_effects:
  def worst: if any(. == "destructive") then "destructive" elif length == 0 or any(. == null) then null else max_by(effect_rank) end;
  def go($script):
    (.metadata.effect // $script) as $own
    | .subcommands |= map(go($script))
    | .metadata.effect = ($own // if .command_fn then null else (.subcommands | map(.metadata.effect) | worst) end);
  .metadata.effect as $script | go($script);

# The worst any invocation can do, or null when that is unknown.
def worst_effect:
  [with_effects | .. | objects | select(has("subcommands")) | .metadata.effect]
  | if any(. == "destructive") then "destructive" elif any(. == null) then null else max_by(effect_rank) end;
