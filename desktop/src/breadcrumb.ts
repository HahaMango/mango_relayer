import type { ComputedRef, InjectionKey } from "vue";

export interface CrumbItem {
  label: string;
  go?: () => void;
}

export const breadcrumbKey: InjectionKey<ComputedRef<CrumbItem[]>> = Symbol("breadcrumb");
