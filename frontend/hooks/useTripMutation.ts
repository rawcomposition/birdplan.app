import toast from "react-hot-toast";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { mutate } from "lib/http";
import { TripDetail } from "@birdplan/shared";
import { useTrip } from "hooks/useTrip";

type Options<TInput, TResponse> = {
  url: string | ((data: TInput) => string);
  method: "POST" | "PUT" | "DELETE" | "PATCH";
  updateCache: (old: TripDetail, data: TInput) => TripDetail;
  onCacheUpdate?: (data: TInput) => void;
  mutationKey?: string[];
  reconcile?: (old: TripDetail, response: TResponse, data: TInput) => TripDetail;
};

type MutationContext = { prevData?: TripDetail } | undefined;

export default function useTripMutation<TInput, TResponse = unknown>({
  url,
  method,
  updateCache,
  onCacheUpdate,
  mutationKey,
  reconcile,
}: Options<TInput, TResponse>) {
  const { trip } = useTrip();
  const queryClient = useQueryClient();

  return useMutation<TResponse, Error, TInput, MutationContext>({
    mutationKey,
    mutationFn: async (input?: TInput) => {
      const res = await mutate(method, typeof url === "function" ? url(input as TInput) : url, input);
      return res;
    },
    onMutate: async (input) => {
      if (!trip?._id) return;
      await queryClient.cancelQueries({ queryKey: [`/trips/${trip?._id}`] });
      const prevData = queryClient.getQueryData<TripDetail>([`/trips/${trip?._id}`]);

      queryClient.setQueryData<TripDetail | undefined>([`/trips/${trip?._id}`], (old) => {
        if (!old) return old;
        return updateCache(old, input);
      });
      onCacheUpdate?.(input);

      return { prevData };
    },
    onSuccess: (response, input) => {
      if (!reconcile || !trip?._id) return;
      queryClient.setQueryData<TripDetail | undefined>([`/trips/${trip._id}`], (old) =>
        old ? reconcile(old, response, input) : old
      );
    },
    onSettled: () => {
      if (reconcile) return;
      queryClient.invalidateQueries({ queryKey: [`/trips/${trip?._id}`] });
    },
    onError: (error, data, context) => {
      toast.error(error.message || "An error occurred");
      queryClient.setQueryData([`/trips/${trip?._id}`], context?.prevData);
    },
  });
}
