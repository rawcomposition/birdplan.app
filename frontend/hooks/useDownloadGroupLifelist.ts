import toast from "react-hot-toast";
import { TripDetail } from "@birdplan/shared";
import useTripLifelist from "hooks/useTripLifelist";
import useTaxonomy from "hooks/useTaxonomy";
import { lifelistToCsv } from "lib/lifelistCsv";
import { downloadBlob } from "lib/download";

export default function useDownloadGroupLifelist(trip?: TripDetail | null) {
  const { isGroup, lifelist } = useTripLifelist(trip);

  const { data: taxonomy } = useTaxonomy({ enabled: isGroup });

  const download = () => {
    if (!taxonomy) {
      toast.error("Taxonomy is still loading, please try again");
      return;
    }
    const byCode = new Map(taxonomy.map((it) => [it.code, it]));
    const species = lifelist
      .map((code) => byCode.get(code))
      .filter((it): it is NonNullable<typeof it> => !!it)
      .map((it) => ({ comName: it.name, sciName: it.sciName }));
    const csv = lifelistToCsv(species);
    const blob = new Blob([csv], { type: "text/csv;charset=utf-8;" });
    downloadBlob(blob, `${trip?.name ? `${trip.name}-` : ""}group-life-list.csv`);
  };

  return { isGroup, download };
}
