# data

Builds the catalogue from nothing and proves it: pull, clean, embed, group, name, export, manifest.
It ships code and row vocabulary. It ships no built data, because each deployer builds their own.

Part of an open video platform. Licensed under either of MIT or Apache 2.0, at your option.

## Run

Python 3.13 and uv. Dependencies are pinned in `uv.lock`.

    cp config/settings.example.toml databuild.toml
    uv run --locked databuild --help

An empty setting turns its feature off, and the stage that needs it says which one. Key settings
hold a path to a file, never a key.

    ./scripts/check                 what must pass before each commit
    databuild sample                the open sample, from nothing
    databuild evidence              which titles have articles and awards, from Wikidata
    databuild lists                 titles people voted on, and titles just out, from TMDB
    databuild pull                  details of the titles those name, and seasons of the kept ones
    databuild refresh               titles that will soon be too old to keep
    databuild all                   clean, embed, group, name, export, manifest, verify
    databuild verify                check a set against its manifest
    databuild age                   fail when a set or a daily file is too old
    databuild keygen PRIVATE PUBLIC make a signing key pair
    databuild files                 print the table of files in a set
    databuild scan .                refuse brand words, addresses and keys

`./scripts/check` cross checks the contract and the type the server reads a set with, so it needs
the `platform` and `server` repositories cloned next to this folder. A check that cannot see one
fails and names it, instead of passing quietly; CI checks both out.

## The stages

| Stage | Reads | Writes |
|---|---|---|
| evidence | Wikidata, no key | `evidence.db` |
| lists | TMDB | `evidence.db` |
| pull | TMDB, one key per deployer, `evidence.db` | `pull.db` |
| clean | `pull.db`, `evidence.db`, optional `card_art.jsonl` | `titles.db` with every title judged, `bar.json`; rows older than six months left out |
| embed | `titles.db`, or a file of open text | master rows of int8 values and a scale |
| group | master rows, optional review vectors | `groups.db`, `groups.npz` |
| name | groups, own vocabulary, optional text model | group names, rows, vocabulary vectors |
| export | everything above | the files a server reads |
| manifest | the output folder | `manifest.json`, `manifest.sig` |

`docs/bar.md` says what puts a title on the shelves and why. `docs/files.md` lists every file of a set, what writes it, whether a stranger can rebuild it, and
what a build gives without it. The manifest stage refuses any file that table does not name.

An operator can put approved wide-card choices in `card_art.jsonl` in the work directory before
`clean`. Each line contains `kind` (`movie` or `tv`), the source `id`, the clean `picture` and
transparent `logo` asset paths, and `at` with left, top, width and height in whole thousandths of
the picture. The rectangle includes transparent padding in the logo file and can extend up to 5%
past the right or bottom crop for that padding. Set `white` to `true`
for an alpha mask painted with the text colour. The catalogue carries the first valid choice for
each title. A title without a choice keeps its usual artwork and uses its name in wide cards.

## The open sample

`databuild sample` builds about 1,000 titles with no key and no private input. Wikidata (CC0) gives
film facts and the TMDB ids that key each title. TVmaze (CC BY-SA 4.0) gives series text, kept in
its own folder with credit. Cards are generated. It needs `open.wikidata_endpoint`,
`open.tvmaze_api_base` and `open.user_agent`.

The sample proves function. Open sources hold no ratings, so every title takes one neutral rating,
and with no certificates every title is refused below 18. Search and row quality on this text are
not measured.

## Scheduled jobs

`jobs/` holds systemd user units. New titles run every six hours at minute 23, popularity runs
daily, and a weekly job asks every source again and builds a new set. That is how a title joins, how a
changed one moves and how a new one leaves its grace. A source that is down stops the job and the
set in service stays. Each job ends with `verify` and `age`, so a stale or wrong set fails the unit, and a failed
unit starts `jobs/alarm`. `~/.config/databuild/env` sets `DATABUILD_HOME`, `DATABUILD_SETTINGS` and
`ALARM_COMMAND`. A full rebuild is run by hand on a GPU machine.

## What needs the contract

See `docs/contract-request.md`.
