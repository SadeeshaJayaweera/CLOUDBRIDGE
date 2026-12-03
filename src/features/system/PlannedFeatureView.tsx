import { Clock } from "lucide-react";
import { Card, CardContent } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";

interface PlannedFeatureViewProps {
  title: string;
  milestone: number;
  description: string;
}

export function PlannedFeatureView({ title, milestone, description }: PlannedFeatureViewProps) {
  return (
    <Card>
      <CardContent className="pt-6">
        <EmptyState
          icon={Clock}
          title={`${title} — Scheduled for Milestone ${milestone}`}
          description={description}
        />
      </CardContent>
    </Card>
  );
}
