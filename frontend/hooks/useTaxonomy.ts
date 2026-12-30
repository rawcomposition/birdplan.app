import { useQuery } from "@tanstack/react-query";
import type { TaxonomySpecies } from "@birdplan/shared";

export default function useTaxonomy({ enabled = true }: { enabled?: boolean } = {}) {
  return useQuery<Required<TaxonomySpecies>[]>({
    queryKey: ["/taxonomy?sciName=1"],
    enabled,
    staleTime: 24 * 60 * 60 * 1000,
    refetchOnWindowFocus: false,
  });
}
