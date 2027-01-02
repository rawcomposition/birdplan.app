import { useQueryClient } from "@tanstack/react-query";
import toast from "react-hot-toast";
import { User } from "@birdplan/shared";
import useMutation from "hooks/useMutation";
import { updateMyParticipant } from "lib/participantCache";

export default function useProfilePhotoMutation<TVariables = void>(method: "PUT" | "DELETE", successMessage: string) {
  const queryClient = useQueryClient();

  return useMutation<User, TVariables>({
    url: "/account/photo",
    method,
    onSuccess: async (user) => {
      await queryClient.cancelQueries({ queryKey: ["/auth/me"] });
      queryClient.setQueryData<User>(["/auth/me"], user);
      updateMyParticipant(queryClient, { photoUrl: user.photoUrl });
      toast.success(successMessage);
    },
  });
}
