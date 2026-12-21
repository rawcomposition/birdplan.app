import toast from "react-hot-toast";
import { Trip } from "@birdplan/shared";
import { getSessionToken } from "lib/sessionToken";
import { downloadBlob } from "lib/download";

export default function useExportKml(trip: Trip | null | undefined, targets: string) {
  return async () => {
    if (!trip) return;
    const toastId = toast.loading("Preparing export...");
    try {
      const res = await fetch(`${import.meta.env.VITE_API_URL}/trips/${trip._id}/export?targets=${targets}`, {
        headers: { Authorization: `Bearer ${getSessionToken() || ""}` },
      });
      if (!res.ok) {
        const json = await res.json().catch(() => null);
        throw new Error(json?.message || "Failed to export trip");
      }
      downloadBlob(await res.blob(), `${trip.name}.kml`);
      toast.dismiss(toastId);
    } catch (error) {
      toast.error(error instanceof Error ? error.message : "Failed to export trip", { id: toastId });
    }
  };
}
