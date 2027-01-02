import React, { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import toast from "react-hot-toast";
import { User } from "@birdplan/shared";
import { Button } from "components/ui/button";
import { Input } from "components/ui/input";
import Field from "components/Field";
import useMutation from "hooks/useMutation";
import { MAX_USER_NAME_LENGTH } from "lib/config";
import { updateMyParticipant } from "lib/participantCache";

type Props = {
  currentName: string;
};

export default function NameForm({ currentName }: Props) {
  const queryClient = useQueryClient();
  const [draft, setDraft] = useState<string | null>(null);

  const value = draft ?? currentName;
  const trimmed = value.trim();
  const canSave = !!trimmed && trimmed !== currentName;

  const mutation = useMutation<unknown, { name: string }>({
    url: "/profile",
    method: "PATCH",
    onSuccess: (_data, { name }) => {
      queryClient.setQueryData<User>(["/auth/me"], (old) => old && { ...old, name });
      updateMyParticipant(queryClient, { name });
      queryClient.invalidateQueries({ queryKey: ["/auth/me"] });
      setDraft((prev) => (prev?.trim() === name ? null : prev));
      toast.success("Name updated");
    },
  });

  const handleSubmit = (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    if (!canSave || mutation.isPending) return;
    mutation.mutate({ name: trimmed });
  };

  return (
    <form onSubmit={handleSubmit} className="max-w-md space-y-4">
      <Field label="Name">
        <Input
          size="sm"
          type="text"
          name="name"
          autoComplete="name"
          aria-label="Name"
          maxLength={MAX_USER_NAME_LENGTH}
          value={value}
          onChange={(e: React.ChangeEvent<HTMLInputElement>) => setDraft(e.target.value)}
          required
        />
      </Field>
      <Button type="submit" loading={mutation.isPending} loadingText="Saving..." disabled={!canSave}>
        Save
      </Button>
    </form>
  );
}
