use std::collections::{HashMap, HashSet};

use serde::Serialize;
use sqlx::SqlitePool;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::models::participant::{Participant, ParticipantListMode, ParticipantStatus};
use crate::models::trip::{TripRow, trip_exists};
use crate::models::user::User;

pub async fn is_trip_editor(
    db: &SqlitePool,
    trip_id: &str,
    user_id: Option<&str>,
) -> AppResult<bool> {
    let Some(user_id) = user_id else {
        return Ok(false);
    };
    let found = sqlx::query_scalar!(
        r#"SELECT 1 AS "found!: i64" FROM participants
        WHERE trip_id = ? AND user_id = ? AND status = 'active' LIMIT 1"#,
        trip_id,
        user_id
    )
    .fetch_optional(db)
    .await?;
    Ok(found.is_some())
}

pub async fn load_editable_trip(
    db: &SqlitePool,
    trip_id: &str,
    user_id: &str,
) -> AppResult<TripRow> {
    if trip_id.is_empty() {
        return Err(AppError::bad_request("Trip ID is required"));
    }
    let trip = TripRow::find(db, trip_id).await?;
    let is_editor = is_trip_editor(db, trip_id, Some(user_id)).await?;
    let trip = trip.ok_or_else(|| AppError::not_found("Trip not found"))?;
    if !is_editor {
        return Err(AppError::forbidden());
    }
    Ok(trip)
}

pub async fn ensure_trip_editor(db: &SqlitePool, trip_id: &str, user_id: &str) -> AppResult<()> {
    let exists = trip_exists(db, trip_id).await?;
    let is_editor = is_trip_editor(db, trip_id, Some(user_id)).await?;
    if !exists {
        return Err(AppError::not_found("Trip not found"));
    }
    if !is_editor {
        return Err(AppError::forbidden());
    }
    Ok(())
}

pub fn is_editor_in_roster(roster: &[Participant], user_id: Option<&str>) -> bool {
    let Some(user_id) = user_id else {
        return false;
    };
    roster
        .iter()
        .any(|p| p.user_id.as_deref() == Some(user_id) && p.status == ParticipantStatus::Active)
}

pub async fn load_active_roster(db: &SqlitePool, trip_id: &str) -> AppResult<Vec<Participant>> {
    Participant::list_active_for_trip(db, trip_id).await
}

pub async fn load_users_by_id(
    db: &SqlitePool,
    roster: &[Participant],
) -> AppResult<HashMap<String, User>> {
    let user_ids: Vec<String> = roster.iter().filter_map(|p| p.user_id.clone()).collect();
    User::find_many(db, &user_ids).await
}

pub fn compute_intersection(lists: &[Vec<String>]) -> Vec<String> {
    let Some((first, rest)) = lists.split_first() else {
        return Vec::new();
    };
    let sets: Vec<HashSet<&str>> = rest
        .iter()
        .map(|list| list.iter().map(String::as_str).collect())
        .collect();
    let mut seen = HashSet::new();
    first
        .iter()
        .filter(|code| seen.insert(code.as_str()))
        .filter(|code| sets.iter().all(|set| set.contains(code.as_str())))
        .cloned()
        .collect()
}

pub fn compute_union(lists: &[Vec<String>]) -> Vec<String> {
    let mut seen = HashSet::new();
    lists
        .iter()
        .flatten()
        .filter(|code| seen.insert(code.as_str()))
        .cloned()
        .collect()
}

pub fn participant_effective_list(
    p: &Participant,
    users_by_id: &HashMap<String, User>,
) -> Vec<String> {
    let Some(user_id) = &p.user_id else {
        return p.lifelist.clone();
    };
    let user = users_by_id.get(user_id);
    let base = match p.list_mode {
        ParticipantListMode::Custom => p.lifelist.clone(),
        ParticipantListMode::World => user.map(|u| u.lifelist.clone()).unwrap_or_default(),
    };
    let exceptions = user.map(|u| u.exceptions.as_slice()).unwrap_or_default();
    if exceptions.is_empty() {
        return base;
    }
    let exceptions: HashSet<&str> = exceptions.iter().map(String::as_str).collect();
    base.into_iter()
        .filter(|code| !exceptions.contains(code.as_str()))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TripViewer {
    pub participant_id: String,
    pub list_mode: ParticipantListMode,
    pub list_updated_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTripLifelist {
    pub is_group: bool,
    pub group_lifelist: Option<Vec<String>>,
    pub union_lifelist: Option<Vec<String>>,
    pub trip_lifelist: Option<Vec<String>>,
    pub viewer_lifelist: Option<Vec<String>>,
    pub viewer: Option<TripViewer>,
}

pub fn resolve_trip_lifelist(
    active_participants: &[Participant],
    users_by_id: &HashMap<String, User>,
    viewer_user_id: Option<&str>,
) -> ResolvedTripLifelist {
    let viewer_p = viewer_user_id.and_then(|viewer_id| {
        active_participants
            .iter()
            .find(|p| p.user_id.as_deref() == Some(viewer_id))
    });
    let viewer = viewer_p.map(|p| TripViewer {
        participant_id: p.id.clone(),
        list_mode: p.list_mode,
        list_updated_at: p.lifelist_updated_at.clone(),
    });
    let viewer_lifelist = viewer_p.map(|p| participant_effective_list(p, users_by_id));
    let is_public_viewer = viewer_p.is_none();

    if active_participants.len() <= 1 {
        let trip_lifelist = active_participants
            .first()
            .filter(|_| is_public_viewer)
            .map(|owner| participant_effective_list(owner, users_by_id));
        return ResolvedTripLifelist {
            is_group: false,
            group_lifelist: None,
            union_lifelist: None,
            trip_lifelist,
            viewer_lifelist,
            viewer,
        };
    }

    let lists: Vec<Vec<String>> = active_participants
        .iter()
        .map(|p| participant_effective_list(p, users_by_id))
        .filter(|list| !list.is_empty())
        .collect();
    let group_lifelist = compute_intersection(&lists);
    let union_lifelist = compute_union(&lists);

    ResolvedTripLifelist {
        is_group: true,
        trip_lifelist: is_public_viewer.then(|| group_lifelist.clone()),
        group_lifelist: Some(group_lifelist),
        union_lifelist: Some(union_lifelist),
        viewer_lifelist,
        viewer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }

    fn participant(
        id: &str,
        user_id: Option<&str>,
        mode: ParticipantListMode,
        lifelist: &[&str],
    ) -> Participant {
        Participant {
            id: id.into(),
            trip_id: "trip".into(),
            status: ParticipantStatus::Active,
            user_id: user_id.map(str::to_string),
            email: None,
            name: None,
            list_mode: mode,
            lifelist: strings(lifelist),
            lifelist_updated_at: None,
            is_owner: false,
            invite_expires_at: None,
        }
    }

    fn user(id: &str, lifelist: &[&str], exceptions: &[&str]) -> User {
        User {
            id: id.into(),
            name: None,
            email: format!("{id}@example.com"),
            photo_file: None,
            legacy_photo_url: None,
            gravatar_checked_at: None,
            lifelist: strings(lifelist),
            lifelist_updated_at: None,
            exceptions: strings(exceptions),
            dismissed_notice_id: None,
            last_active_at: None,
            last_authenticated_at: None,
            is_admin: false,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn users(list: Vec<User>) -> HashMap<String, User> {
        list.into_iter().map(|u| (u.id.clone(), u)).collect()
    }

    #[test]
    fn intersection_keeps_first_list_order_and_dedupes() {
        let lists = vec![
            strings(&["c", "a", "b", "a"]),
            strings(&["a", "b", "c"]),
            strings(&["b", "c"]),
        ];
        assert_eq!(compute_intersection(&lists), strings(&["c", "b"]));
        assert!(compute_intersection(&[]).is_empty());
    }

    #[test]
    fn union_keeps_first_seen_order() {
        let lists = vec![strings(&["b", "a"]), strings(&["a", "c", "b"])];
        assert_eq!(compute_union(&lists), strings(&["b", "a", "c"]));
    }

    #[test]
    fn effective_list_uses_mode_and_exceptions() {
        let users = users(vec![user("u1", &["a", "b", "c"], &["b"])]);
        let world = participant("p1", Some("u1"), ParticipantListMode::World, &["x"]);
        assert_eq!(
            participant_effective_list(&world, &users),
            strings(&["a", "c"])
        );
        let custom = participant("p1", Some("u1"), ParticipantListMode::Custom, &["b", "x"]);
        assert_eq!(participant_effective_list(&custom, &users), strings(&["x"]));
        let named = participant("p2", None, ParticipantListMode::Custom, &["b", "y"]);
        assert_eq!(
            participant_effective_list(&named, &users),
            strings(&["b", "y"])
        );
        let missing = participant("p3", Some("gone"), ParticipantListMode::World, &["z"]);
        assert!(participant_effective_list(&missing, &users).is_empty());
    }

    #[test]
    fn solo_trip_shows_owner_list_to_public_only() {
        let users = users(vec![user("u1", &["a", "b"], &[])]);
        let roster = vec![participant(
            "p1",
            Some("u1"),
            ParticipantListMode::World,
            &[],
        )];

        let public = resolve_trip_lifelist(&roster, &users, None);
        assert!(!public.is_group);
        assert_eq!(public.trip_lifelist, Some(strings(&["a", "b"])));
        assert_eq!(public.viewer, None);
        assert_eq!(public.viewer_lifelist, None);

        let stranger = resolve_trip_lifelist(&roster, &users, Some("other"));
        assert_eq!(stranger.trip_lifelist, Some(strings(&["a", "b"])));

        let owner = resolve_trip_lifelist(&roster, &users, Some("u1"));
        assert_eq!(owner.trip_lifelist, None);
        assert_eq!(owner.viewer_lifelist, Some(strings(&["a", "b"])));
        assert_eq!(
            owner.viewer,
            Some(TripViewer {
                participant_id: "p1".into(),
                list_mode: ParticipantListMode::World,
                list_updated_at: None,
            })
        );

        let empty = resolve_trip_lifelist(&[], &users, None);
        assert_eq!(empty.trip_lifelist, None);
        assert!(!empty.is_group);
    }

    #[test]
    fn group_trip_intersects_non_empty_lists() {
        let users = users(vec![
            user("u1", &["a", "b", "c"], &[]),
            user("u2", &["c", "b", "d"], &["d"]),
        ]);
        let roster = vec![
            participant("p1", Some("u1"), ParticipantListMode::World, &[]),
            participant("p2", Some("u2"), ParticipantListMode::World, &[]),
            participant("p3", None, ParticipantListMode::Custom, &[]),
        ];

        let public = resolve_trip_lifelist(&roster, &users, None);
        assert!(public.is_group);
        assert_eq!(public.group_lifelist, Some(strings(&["b", "c"])));
        assert_eq!(public.union_lifelist, Some(strings(&["a", "b", "c"])));
        assert_eq!(public.trip_lifelist, Some(strings(&["b", "c"])));

        let member = resolve_trip_lifelist(&roster, &users, Some("u2"));
        assert_eq!(member.trip_lifelist, None);
        assert_eq!(member.viewer_lifelist, Some(strings(&["c", "b"])));
        assert_eq!(member.viewer.unwrap().participant_id, "p2");
    }

    #[test]
    fn roster_editor_check_requires_active_user() {
        let mut pending = participant("p1", Some("u1"), ParticipantListMode::World, &[]);
        pending.status = ParticipantStatus::Pending;
        let active = participant("p2", Some("u2"), ParticipantListMode::World, &[]);
        let roster = vec![pending, active];
        assert!(!is_editor_in_roster(&roster, Some("u1")));
        assert!(is_editor_in_roster(&roster, Some("u2")));
        assert!(!is_editor_in_roster(&roster, None));
    }
}
