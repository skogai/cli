# DECISIONS

Settled choices, one file each in [`.skogai/knowledge/decisions/`](.skogai/knowledge/decisions/). Check them before proposing an alternative.

```sh
skogai decisions ls                                  # all of them, by date
skogai decisions show <name>
skogai decisions new <name> --status accepted --decider skogix
skogai decisions supersede <old> <new>               # when one fully replaces another
skogai decisions check                               # frontmatter and links
```

Without the command, list the directory: the file names say what was decided. The command is a [hub](https://github.com/skogai/skogai) extension. Roadmap order and cross-repo decisions (agent identity, mail) are in the hub's [`.skogai/knowledge/decisions/`](https://github.com/skogai/skogai/tree/master/.skogai/knowledge/decisions).
