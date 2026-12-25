import type { StatsReview } from '../src/lib/generated/StatsReview'
import type { StatsYear } from '../src/lib/generated/StatsYear'

export const review: StatsReview
export const yearReview: StatsReview & { year: StatsYear }
