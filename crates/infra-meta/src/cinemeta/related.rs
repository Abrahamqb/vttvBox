//! Relacionados de una ficha (AD-82): lo que protagoniza su reparto y, para completar, lo más
//! popular de su género principal.

use super::{Card, CinemetaClient, Page, decode, encode, invalid, kind_name, spanish, valid_cards};
use crate::images::is_metahub_image;
use application::{
    MAX_RELATED, MetadataError as Error, MetadataProvider, RelatedProvider, fold_name,
};
use domain::{Title, TitleDetails, TitleKind};
use std::collections::HashSet;

/// Protagonistas que se buscan: los que declara Cinemeta.
const STARS: usize = 3;
/// Fichas que se leen como mucho por protagonista.
const PER_STAR: usize = 4;

/// Las peticiones de una tanda, a la vez.
fn at_once<T: Sync, R: Send>(
    items: &[T],
    run: impl Fn(&T) -> Result<R, Error> + Sync,
) -> Vec<Result<R, Error>> {
    std::thread::scope(|scope| {
        let run = &run;
        let tasks: Vec<_> = items
            .iter()
            .map(|item| scope.spawn(move || run(item)))
            .collect();
        tasks
            .into_iter()
            .map(|task| task.join().unwrap_or_else(|_| Err(invalid())))
            .collect()
    })
}

fn has_cover(card: &Card) -> bool {
    card.poster.as_deref().is_some_and(is_metahub_image)
}

impl CinemetaClient {
    fn top(&self, kind: TitleKind, extra: &str) -> Result<Vec<Card>, Error> {
        let page: Page = self.get(&format!("catalog/{}/top/{extra}", kind_name(kind)))?;
        Ok(valid_cards(page, kind).collect())
    }

    /// La ficha `imdb`, si tiene a `star` (ya sin acentos ni mayúsculas) en su reparto.
    fn starring(&self, kind: TitleKind, imdb: &str, star: &str) -> Result<Option<Title>, Error> {
        let meta = self.meta(kind, imdb)?;
        let cast = meta.cast.unwrap_or_default();
        if !cast.iter().any(|name| fold_name(&decode(name)) == star) {
            return Ok(None);
        }
        let id = self.identity(kind, imdb, meta.card.moviedb_id)?;
        Ok(Some(meta.card.title(kind, id)))
    }

    /// Primera página del género `name` (como se muestra), sin pedir ninguna ficha.
    fn popular_in(&self, kind: TitleKind, name: &str) -> Result<Vec<Card>, Error> {
        match self
            .english_genres(kind)?
            .into_iter()
            .find(|genre| spanish(genre.name.clone()) == name)
        {
            Some(genre) => self.top(kind, &format!("genre={}", encode(&genre.name))),
            None => Ok(Vec::new()),
        }
    }
}

impl RelatedProvider for CinemetaClient {
    fn related(&self, details: &TitleDetails) -> Result<Vec<Title>, Error> {
        let (kind, id) = (details.title.kind, details.title.id);
        let mut seen = HashSet::from([self.imdb_id(kind, id)?.ok_or_else(invalid)?]);
        self.catalog(kind)?;
        let mut failure = None;

        let stars: Vec<_> = details.cast.iter().take(STARS).collect();
        let found = at_once(&stars, |star| {
            self.top(kind, &format!("search={}", encode(&star.name)))
        });
        let mut queues = Vec::new();
        for (star, cards) in stars.iter().zip(found) {
            let star = fold_name(&star.name);
            let cards = cards.unwrap_or_else(|error| {
                failure = Some(error);
                Vec::new()
            });
            // Sin pedir nada: un título que lleva el nombre de la persona suele ser sobre ella.
            let queue: Vec<_> = cards
                .into_iter()
                .filter(|card| has_cover(card) && !fold_name(&decode(&card.name)).contains(&star))
                .filter(|card| seen.insert(card.id.clone()))
                .take(PER_STAR)
                .map(|card| (card.id, star.clone()))
                .collect();
            queues.push(queue.into_iter());
        }
        // Uno de cada protagonista por turno.
        let mut candidates = Vec::new();
        for _ in 0..PER_STAR {
            candidates.extend(queues.iter_mut().filter_map(Iterator::next));
        }
        let mut titles = Vec::new();
        for title in at_once(&candidates, |(imdb, star)| self.starring(kind, imdb, star)) {
            match title {
                Ok(title) => titles.extend(title),
                Err(error) => failure = Some(error),
            }
        }

        let genre = details.genres.first();
        if titles.len() < MAX_RELATED
            && let Some(name) = genre
        {
            match self.popular_in(kind, name) {
                Ok(cards) => {
                    let mut taken: HashSet<u64> = titles.iter().map(|t: &Title| t.id).collect();
                    for card in cards {
                        let complete = has_cover(&card)
                            && card
                                .description
                                .as_ref()
                                .is_some_and(|d| !d.trim().is_empty());
                        if titles.len() == MAX_RELATED || !complete || seen.contains(&card.id) {
                            continue;
                        }
                        // Sin identidad conocida habría que pedir su ficha: se deja fuera.
                        let known = self.ids.id_for(kind, &card.id).ok().flatten();
                        if known.is_none() && card.moviedb_id.is_none() {
                            continue;
                        }
                        let id = match known {
                            Some(id) => id,
                            None => self.identity(kind, &card.id, card.moviedb_id)?,
                        };
                        if taken.insert(id) {
                            titles.push(card.title(kind, id));
                        }
                    }
                }
                Err(error) => failure = Some(error),
            }
        }
        match failure {
            Some(error) if titles.is_empty() => Err(error),
            _ => Ok(titles),
        }
    }
}
