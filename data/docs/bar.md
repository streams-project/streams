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
| Viewers | a quarter of the votes usual for its kind, language and decade, and at least 3 | as many as usual, and at least 10 |
| Age boards | 1 country's certificate, and it can be watched somewhere | 2 countries for a film, 4 for a series |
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
| no votes | 0.22 | 0.24 |
| under a quarter of the usual votes | 0.35 to 0.41 | 0.36 to 0.49 |
| a quarter to a half | 0.72 | 0.52 |
| a half to the usual | 0.81 | 0.71 |
| once to twice the usual | 0.91 | 0.79 |
| no board | 0.43 | 0.29 |
| 1 board, nowhere to watch | 0.49 | 0.45 |
| 1 board, and somewhere to watch | 0.72 | 0.57 |
| 2 boards | 0.99 | 0.67 |
| 4 boards | 1.00 | 0.97 |
| in a shop with a trailer, no board | 0.55 | 0.59 |
| channel under half vouched for | | 0.52 |
| channel 70 percent or more | | 0.88 |

The final score uses other evidence, which no rule reads.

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
- **Shorts** need a proof and a second group. A film nobody timed needs a proof, since most are shorts.
- **Known to be bad** is a settled rating under 4 with 20 votes or more. Such a title leaves search too,
  unless enough articles say it is famous for it.
- **One work with two entries** is recognised by the same Wikidata item or the same IMDb id. The better
  known entry stays. A shared name proves nothing.

## Tried and dropped

- An article in the title's own language as a proof. With the same number of articles it is backed no
  more often than without one (films with one article: 0.62 with, 0.66 without).
- A shop and a trailer as a sign: 0.55 against 0.43 for films with no board. Anybody can sell their
  own film.
- Finding machine-filled editions by how many votes their titles have. The noise of 8,000 titles
  was larger than the effect, and it blamed the English edition for covering Indian films.

## What the pull asks about

`evidence` asks Wikidata which TMDB ids have articles and awards. `lists` asks TMDB for every title
with 3 votes or more and for every title that came out in the last 180 days or will in the next. `pull`
fetches what either names and the daily export says still exists, the best spoken for first, so a run
that is stopped has the titles that matter. Nothing is left out for being unpopular. Seasons are fetched
for kept series only.
