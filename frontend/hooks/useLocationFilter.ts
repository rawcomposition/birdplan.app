import { Combobox } from "@base-ui/react/combobox";

type Location = { id: string; name: string };

export default function useLocationFilter() {
  const { contains } = Combobox.useFilter();
  return (location: Location, query: string) => {
    const trimmed = query.trim();
    return contains(location.name, trimmed) || location.id.toLowerCase() === trimmed.toLowerCase();
  };
}
