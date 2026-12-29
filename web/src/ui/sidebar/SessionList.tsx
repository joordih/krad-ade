import { urgentIn } from "../../state/attention";
import type { SessionItem, SessionPlace } from "../../state/sessions";
import { sessionTree } from "../../state/sessionTree";
import type { AppState, AppStore } from "../../state/store";
import { sessionNotice } from "./sessionDetail";
import { SessionRow } from "./SessionRow";

function isAt(place: SessionPlace | undefined, item: SessionItem): boolean {
  return place?.runtime === item.runtime && place.environment === item.environment && place.session === item.session.id;
}

function placeOf(item: SessionItem): SessionPlace {
  return { runtime: item.runtime, environment: item.environment, session: item.session.id };
}

export function noticeOf(state: AppState, item: SessionItem) {
  const waiting = state.views[item.runtime]?.attention.waiting ?? [];
  return sessionNotice(item.state, urgentIn(waiting, item.environment, item.nodes.map((node) => node.id)));
}

export function SessionList({
  store,
  state,
  items,
  selected,
  wide,
  onSelect,
}: {
  store: AppStore;
  state: AppState;
  items: readonly SessionItem[];
  selected: SessionPlace | undefined;
  wide: boolean;
  onSelect: (place: SessionPlace | undefined) => void;
}) {
  return sessionTree(items).map(({ item, twig }) => (
    <SessionRow
      key={`${item.runtime}/${item.environment}/${item.session.id}`}
      store={store}
      item={item}
      twig={twig}
      selected={isAt(selected, item)}
      notice={noticeOf(state, item)}
      settings={state.views[item.runtime]?.snapshot?.settings}
      wide={wide}
      onSelect={() => onSelect(placeOf(item))}
      onClosed={() => {
        if (isAt(selected, item)) onSelect(undefined);
      }}
    />
  ));
}
