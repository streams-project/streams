# The bar

What puts a title on the shelves, the reason for each rule, and the measurement behind each number.
The code is `clean/proof.py`; every number is a setting under `[bar]`.

## The idea

A title gets in because people who do not copy one another say it is real and known. Popularity is
not one of them: between October and December 2026 the middle film lost a third of its popularity
number while nothing about it changed, and the number favours one language.

| Who speaks | A sign | A proof |
|---|---|---|
| Encyclopaedia writers | 1 article | 3 articles for a film, 5 for a series |
| Film archives and databases | 15 of them list it | never |
| People who retell the story in their language | 4 languages | 9 languages |
| Viewers | a quarter of the votes usual for its kind, language and decade, and at least 3 | as many as usual, and at least 10 |
| Age boards | 2 countries, or 1 and it can be watched somewhere | 2 countries for a film, 4 for a series |
| Channels | 60 percent of the channel's other series are vouched for | never |
| Prize givers | | 1 award |
| Paid services | | off, until the operator names some in `services` |

One proof, or signs of two groups, puts a title in the view `catalog`, which rows read. Everything
else that is not adult, not a second entry of the same work and not known to be bad goes in the view
`catalog_search`: it can be found by name and no row shows it. Every title keeps its shelf, its stage,
its score and every reason, in the columns `shelf`, `stage`, `proof` and `reasons`.

## How the numbers were set

On 2026-12-29 a sample was drawn for this alone: 5,800 titles from the 358,689 that Wikidata links
to TMDB, and 2,400 from all of TMDB, each counted for the share it stands for. For each amount of
one kind of evidence, the table gives how often another, separate group backs the same title. With no
evidence at all that is 22 to 29 percent. Three in four counts as a proof, one in two as a sign.

| Evidence | Films backed | Series backed |
|---|---|---|
| no article | 0.29 | 0.28 |
| 1 article | 0.60 to 0.66 | 0.39 to 0.80 |
| 2 articles | 0.69 to 0.73 | 0.54 to 0.79 |
| 3 or 4 articles | 0.76 to 0.83 | 0.67 to 0.75 |
| 5 to 8 articles | 0.81 to 1.00 | 0.85 to 0.96 |
| listed by 0 archives and databases | 0.18 | 0.19 |
| listed by 5 to 9 | 0.42 | 0.38 to 0.52 |
| listed by 10 to 14 | 0.54 | 0.69 |
| listed by 15 or more | 0.88 | 0.92 |
| listed by 15 or more, and no article | 0.77 | 0.96 |
| story told in 1 language, backed by articles or archives | 0.28 | 0.19 |
| in 4 or 5 of the 17 kept languages | 0.71 | 0.51 |
| in 6 to 8 | 0.82 | 0.71 |
| in 9 or more | 0.98 | 0.91 |
| no votes | 0.22 | 0.24 |
| under a quarter of the usual votes | 0.35 to 0.41 | 0.36 to 0.49 |
| a quarter to a half | 0.72 | 0.52 |
| a half to the usual | 0.81 | 0.71 |
| once to twice the usual | 0.91 | 0.79 |
| no board | 0.43 | 0.29 |
| 1 board, nowhere to watch | 0.49 | 0.45 |
| 1 board, and somewhere to watch | 0.72 | 0.57 |
| 2 boards | 0.99 | 0.67 |
| 2 boards, nowhere to watch | 0.96 | 0.96 |
| 4 boards | 1.00 | 0.97 |
| in a shop with a trailer, no board | 0.55 | 0.59 |
| channel under half vouched for | | 0.52 |
| channel 70 percent or more | | 0.88 |

## What it scores

Scored on 2026-12-29 on evidence no rule reads: titles seen on a large service's own pages, titles
with an award, and a fair draw from all of TMDB. The honest score has that service and all awards switched off.

Through the server, which is what a viewer gets. A row also asks for a poster and a rating that is not poor:

| | Old rule | Signals off | Signals on |
|---|---|---|---|
| titles of the large service that a row may hold | 62.9% | **93.9%** | 94.1% |
| titles with an award | 34.6% | **89.7%** | 96.0% |
| titles of the fair draw | 4.5% | 17.8% | 17.9% |
| wanted titles ranked above others of their kind, side and era (0.5 is chance) | 0.851 | **0.938** | 0.955 |
| films, scaled to all of TMDB | 20,700 | 188,200 (173,000 to 204,500) | 188,600 |
| series | 25,100 | 55,200 (50,200 to 60,500) | 55,300 |
| Kids: titles let in, and those some board keeps from children | | 186, none | 186, none |

The usual values of these builds came from 14,626 titles, 45 percent of them the scored ones. The fair draw rose
from 13.6% by 0.7 points for retellings and two boards, and 3.5 points for titles that have
a poster and no wide picture. Those stand after others in a row.

**The coordinator's hidden run**, 2026-12-30, on the half of the evidence no rule was set on. The judge alone, with the
seventeen languages:

| | Signals off | Signals on |
|---|---|---|
| titles of the large service | 97.0% | 97.3% |
| titles with an award | 89.9% | 97.9% |
| titles of the fair draw | 18.1% | 18.2% |
| order | 0.937 | 0.961 |

The judge alone, before the row's own test and before retellings and two boards were counted, with the usual
values learned from the separate sample only: 94.6% and 90.7% with signals off, 95.2% and 97.3% with them on.

**The service's number has a limit.** The row rating of 5 was set after seeing that this service shows 7.4% of
its titles under 5.5 and 1.7% under 5. The other thresholds were set without it.

**The award column is not fully independent.** Awards, articles and the count of databases all come from
Wikidata, and a title can only have an award there if it has an entry there. An entry alone earns
nothing, but people who enter awards also enter articles and database ids, so that column flatters the
bar. The large service's column does not have this fault and is the one to trust.

Known weak spots: award winners in Chinese (22 of 41 kept with awards off). Most have one article, no
votes and no certificate, since mainland China has no age board. No general rule was found that keeps them and
not the titles that look the same. They can be found by name, and awards, which are on by default, keep
93 percent of them.

## Rules that need a word

- **Usual votes** are the middle vote count of the titles of one kind, language and decade that have an
  article. A Malayalam film is measured against Malayalam films. A group under 20 titles takes the
  middle of its decade.
- **Editions filled in by a machine** are found by every build. People write about what they know, so
  a real edition covers famous titles far more readily than lesser ones: the odds are 1.9 to 9 times
  higher. In the sample the Welsh edition stands at 0.96 and the Uzbek one at 0.76, so they cover both alike and do
  not count. A name can be added by hand in `hollow_editions`.
- **A channel** never proves a title alone, because its record is about other series, and a series
  does not count towards the record that vouches for it.
- **New titles** need one sign and not two for 180 days. Being new is not a sign. After that they are
  judged like any other, on facts asked for again every month.
- **Titles that are not out** wait on the shelf `soon`, with one sign, and only a list of what is coming
  shows them.
- **Shorts** need a proof and a second group. A running time TMDB lacks is taken from Wikidata. A film
  neither has timed counts as a feature when Wikidata knows it: of 46 such films it could settle, one
  was a short. Otherwise it needs a proof.
- **Archives and databases** are counted by the identifiers of a Wikidata entry. They never prove a
  title alone, because machines copy such lists.
- **Known to be bad** is a settled rating under 4 with 20 votes or more. Such a title leaves search too,
  unless enough articles say it is famous for it.
- **One work with two entries** is recognised by the same Wikidata item or the same IMDb id. The better
  known entry stays. A shared name proves nothing.

## Tried and dropped

- Asking more of titles that languages and a few voters bring in. In a fresh draw of 529 titles with few votes and no
  Wikidata entry, and in the first sample, 45 were in for that alone. Three at most were suggestive (7 percent, 2 to
  18 with 95 percent confidence), none carried a suggestive keyword, and a row refuses those that do. On the
  scored titles it was 1 of 17. One in ten was the line for a change, so the sign stays as it is.
- An article in the title's own language as a proof. With the same number of articles it is backed no
  more often than without one (films with one article: 0.62 with, 0.66 without).
- A shop and a trailer as a sign: 0.55 against 0.43 for films with no board. Anybody can sell their
  own film.
- Finding machine-filled editions by how many votes their titles have. The noise of 8,000 titles
  was larger than the effect, and it blamed the English edition for covering Indian films.

## What the pull asks about

`evidence` asks Wikidata which TMDB ids have articles, awards and other identifiers. `lists` asks TMDB for every title
with 3 votes or more and for every title that came out in the last 180 days or will in the next. `pull`
fetches what either names and the daily export says still exists, the best spoken for first, so a run
that is stopped has the titles that matter. Nothing is left out for being unpopular. Seasons are fetched
for kept series only. `refresh` renews answers from 150 days, those of new titles from 30, and a week's
share of the oldest every time, so a first pull does not fall due all at once.

## In a row, and for children

- A row takes a title from the shelf when it has a poster and its settled rating is 5 or more, 4.5 on pages of
  chosen members, reality and children's titles. A settled rating is pulled to 6 while few have voted. A title rated
  worse is found by name.
- No wide picture is asked for. None of 80 such titles had one in any language on TMDB, and every app draws the
  poster in a wide place. A banner still needs one.
- A child's profile needs a certificate, a children's genre and no blocked word. A reality show also needs
  a fact that it is for children: a Kids or Family genre, a children's channel, a written profile naming them, or a
  board that calls it fit for everyone. A PG alone is not one. A 15 from any board, a 12 from one
  of the ten busiest, or 12s from a fifth of them keep a title out. A board that calls many grown-up titles fit
  for everyone (India, France, Japan, Italy, the Philippines) does not open a title alone.
- Of 361 titles some board calls fit for all, 38 percent reach an older child. Of the 159 among them in a children's genre
  it is 81 percent. Most of the rest are dramas,
  comedies and documentaries that are harmless and not made for children.

## Wide tiles and title art

Measured on 2026-12-30 on 1,000 titles drawn from the 6,758 row-eligible titles of the demo set
(250 each of films and series, split at the middle of the server's row ranking order). A titled wide
picture means an English landscape backdrop from TMDB (`iso_639_1 = "en"`, width 780 or more,
aspect ratio at least 1.3; every one returned was 1280 to 3840 wide and 16:9, with none narrower or
upright). A usable logo means an English or textless raster logo (the server leaves `.svg` files
out).

| Row-eligible group | Titles in set | Sample | Titled English landscape | Usable logo only | Neither (clean backdrop or poster, name only) |
|---|---:|---:|---:|---:|---:|
| Films, upper half | 2,307 | 250 | 123 (49.2%) | 43 (17.2%) | 84 (33.6%, 1 poster-only) |
| Films, lower half | 2,308 | 250 | 21 (8.4%) | 19 (7.6%) | 210 (84.0%, 81 poster-only) |
| Series, upper half | 1,071 | 250 | 140 (56.0%) | 66 (26.4%) | 44 (17.6%, 2 poster-only) |
| Series, lower half | 1,072 | 250 | 49 (19.6%) | 29 (11.6%) | 172 (68.8%, 48 poster-only) |
| Weighted total | 6,758 | 1,000 | 31.6% | 14.5% | 53.9% |

Among the top 50 sampled titles of each upper half (roughly the top tenth that land on first
screens), 74.0% of films and 80.0% of series carry a titled English landscape backdrop, and another
18.0% and 16.0% carry a usable logo, leaving 8.0% of top films and 4.0% of top series needing text.

Three findings govern how this should be built:

- **Zero extra pull calls.** `pull/tmdb.py` already requests `append_to_response=...images...` with
  `include_image_language=en,null`, so English titled backdrops arrive inside the existing title
  call. Of the 333 sampled titles with an English titled backdrop, 319 (95.8%) also have a separate
  clean (`iso_639_1: null`) backdrop for hero and title pages; 14 have only the titled one.
- **Raster logos before SVG.** Seven sampled titles held an `.svg` as `logo_path`, which the server
  strips, even though five of the seven also had an English `.png` logo. `pick_logo` should prefer
  raster logos over `.svg`.
- **A separate image role is required.** Today `ImageRole::Backdrop` is shared on one `Tile`
  between resting wide tiles (which draw no logo or title text on web, Desktop and Mac) and hover
  peeks, search grids and TV focused cards (which always composite a scrim plus logo or title name
  over `Backdrop`). Replacing `Backdrop` on row tiles would draw double titles on peeks, search
  grids and TVs while still leaving 51 to 92 percent of resting computer tiles nameless. Carrying a
  titled wide card needs a distinct `ImageRole` in the contract plus a logo/name fallback on resting
  wide tiles in the three computer apps.
