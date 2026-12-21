import toast from "react-hot-toast";
import { useMutation as tanMutation, UseMutationOptions } from "@tanstack/react-query";
import { mutate } from "lib/http";

type Options<TData, TVariables, TContext> = Omit<
  UseMutationOptions<TData, Error, TVariables, TContext>,
  "mutationFn"
> & {
  url: string;
  method: "POST" | "PUT" | "DELETE" | "PATCH";
  showToastError?: boolean;
};

export default function useMutation<TData = unknown, TVariables = unknown, TContext = unknown>({
  url,
  method,
  showToastError = true,
  onError,
  ...options
}: Options<TData, TVariables, TContext>) {
  return tanMutation<TData, Error, TVariables, TContext>({
    mutationFn: async (data?: TVariables) => {
      const res = await mutate(method, url, data);
      return res as TData;
    },
    onError: (err, variables, onMutateResult, context) => {
      if (showToastError) toast.error(err.message || "An error occurred");
      if (onError) onError(err, variables, onMutateResult, context);
    },
    ...options,
  });
}
