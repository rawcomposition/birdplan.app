import { Button } from "components/ui/button";
import { Card } from "components/ui/card";
import { useUser } from "hooks/useUser";
import PublicPage from "components/PublicPage";
import { cn } from "lib/utils";

const sections = [
  {
    title: "Target species",
    body: "Detailed profiles for every target on your trip, with hotspots ranked by frequency, seasonality at a glance, and recent eBird sightings mapped across the entire region.",
    image: "/home-species.jpg",
    alt: "Yellow-throated Toucan target page with a frequency chart, ranked hotspots, and a map of recent reports in Costa Rica",
  },
  {
    title: "Recent checklists",
    body: "A clear picture of your chances at any hotspot, combining a target's long-term frequency with results from the most recent checklists.",
    image: "/home-checklists.jpg",
    alt: "Hotspot checklists for Yellow-throated Toucan, with a check or an X for each recent checklist",
  },
  {
    title: "Recommended hotspots",
    body: "The most productive hotspots in your region, ranked by how many of your targets are regularly reported there.",
    image: "/home-recommended.jpg",
    alt: "Recommended hotspots in Costa Rica, ranked by number of targets and shown on the map",
  },
  {
    title: "Trip itinerary",
    body: "A day-by-day plan for your hotspots, lodging, and other stops, with travel times and distances calculated automatically.",
    image: "/home-itinerary.jpg",
    alt: "Trip itinerary with stops for each day and the travel time between them",
  },
  {
    title: "Group trips",
    body: "Shared planning for everyone on the trip, with individual life lists, mutual targets that the whole group still needs, and a public link for anyone following along.",
    image: "/home-group.jpg",
    alt: "Group targets list filtered to mutual targets, with hotspots on the map",
  },
];

const extras = [
  {
    name: "Offline access",
    description: (
      <>
        Sync your trip with the{" "}
        <Button variant="link" href="https://openbirding.org/" target="_blank" rel="noopener noreferrer">
          OpenBirding
        </Button>{" "}
        iPhone app and use it offline in the field.
      </>
    ),
  },
  {
    name: "Explore",
    description: "Browse eBird hotspots anywhere in the world without starting a trip, and save the good ones to lists.",
  },
  {
    name: "Refine your area",
    description: "Only visiting part of a region? Draw an outline and your hotspots and targets are limited to it.",
  },
  {
    name: "Trip life lists",
    description: "Working on a country or year list? Use a custom life list for that trip instead of your world list.",
  },
  {
    name: "Starred targets",
    description: "Star the species you care about most and filter your targets down to them.",
  },
  {
    name: "Notes",
    description: "Keep notes on any hotspot, marker, or itinerary day.",
  },
];

export default function BirdPlan() {
  const { user } = useUser();
  const startHref = user?._id ? "/trips" : "/signup";

  return (
    <PublicPage documentTitle="BirdPlan.app - Plan Your Next Birding Adventure">
      <div className="flex flex-col items-center pt-12 text-center md:pt-16 lg:pt-20">
        <h1 className="text-4xl font-bold text-foreground sm:text-5xl lg:text-6xl">Plan your next birding adventure</h1>
        <p className="mt-6 max-w-2xl text-lg text-pretty text-secondary-foreground sm:text-xl">
          BirdPlan.app is a free tool for birders planning their next trip. Find your target species, see recent
          reports, save hotspots, build an itinerary, and more!
        </p>
        <Button size="lg" href={startHref} className="mt-8">
          Get started
        </Button>
      </div>

      <div className="relative mx-auto mt-12 mb-16 max-w-7xl overflow-hidden md:mt-16 md:mb-28 lg:px-8">
        <img
          src="/screenshot7.jpg"
          alt="BirdPlan trip map showing hotspots around Uvita, Costa Rica, with one hotspot's targets open"
          className="mb-[-12%] rounded-xl shadow-2xl ring-1 ring-foreground/10"
          width="2400"
          height="1500"
        />
        <div className="relative" aria-hidden="true">
          <div className="absolute -inset-x-20 bottom-0 bg-linear-to-t from-background pt-[7%]" />
        </div>
      </div>

      <div className="mx-auto max-w-6xl space-y-16 md:space-y-24 lg:space-y-28">
        {sections.map((section, index) => (
          <section key={section.title} className="grid items-center gap-8 lg:grid-cols-12 lg:gap-14">
            <div className={cn("lg:col-span-5", index % 2 === 1 && "lg:order-last")}>
              <h2 className="text-2xl font-bold tracking-tight text-balance text-foreground sm:text-3xl">
                {section.title}
              </h2>
              <p className="mt-4 text-base leading-7 text-pretty text-secondary-foreground">{section.body}</p>
            </div>
            <img
              src={section.image}
              alt={section.alt}
              className="rounded-xl shadow-lg ring-1 ring-foreground/10 lg:col-span-7"
              width="1600"
              height="1280"
              loading="lazy"
            />
          </section>
        ))}
      </div>

      <section className="mx-auto mt-20 max-w-6xl md:mt-28">
        <h2 className="text-2xl font-bold tracking-tight text-foreground sm:text-3xl">Also in BirdPlan</h2>
        <dl className="mt-8 grid gap-x-10 gap-y-8 sm:grid-cols-2 lg:grid-cols-3">
          {extras.map((extra) => (
            <div key={extra.name} className="border-t border-border pt-4">
              <dt className="font-semibold text-foreground">{extra.name}</dt>
              <dd className="mt-1 text-sm leading-6 text-secondary-foreground">{extra.description}</dd>
            </div>
          ))}
        </dl>
      </section>

      <Card className="mx-auto my-20 flex max-w-6xl flex-col items-center gap-6 p-8 text-center md:my-28 md:flex-row md:gap-8 md:p-10 md:text-left">
        <img src="/me.jpg" alt="" className="size-20 shrink-0 rounded-full object-cover" />
        <div className="flex-1">
          <h2 className="text-xl font-bold text-foreground">Built by a birder, for birders</h2>
          <p className="mt-2 text-balance text-secondary-foreground">
            I wanted a better way to plan my own trips, so I built BirdPlan. It&apos;s free and open source.
          </p>
          <p className="mt-3 flex flex-wrap justify-center gap-x-5 gap-y-1 text-sm md:justify-start">
            <Button variant="link" href="/whats-new">
              What&apos;s new
            </Button>
            <Button variant="link" href="/support">
              Support the project
            </Button>
            <Button
              variant="link"
              href="https://github.com/rawcomposition/birdplan.app"
              target="_blank"
              rel="noreferrer"
            >
              View it on GitHub
            </Button>
          </p>
        </div>
        <Button size="lg" href={startHref}>
          Get started
        </Button>
      </Card>
    </PublicPage>
  );
}
