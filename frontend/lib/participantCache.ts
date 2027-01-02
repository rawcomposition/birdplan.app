import type { QueryClient } from "@tanstack/react-query";
import type { ParticipantView } from "@birdplan/shared";

const PARTICIPANTS_KEY_REGEX = /^\/trips\/[^/]+\/participants$/;

export function updateMyParticipant(
  queryClient: QueryClient,
  changes: Partial<Pick<ParticipantView, "name" | "photoUrl">>
) {
  queryClient.setQueriesData<ParticipantView[]>(
    { predicate: ({ queryKey }) => PARTICIPANTS_KEY_REGEX.test(String(queryKey[0])) },
    (old) => old?.map((p) => (p.isMe ? { ...p, ...changes } : p))
  );
  queryClient.invalidateQueries({ queryKey: ["/trips"] });
}
