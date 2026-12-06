import { createRouter, createWebHistory, type RouteRecordRaw, type Router } from 'vue-router'

/** The app's routes. The gallery exists only in `--mode gallery` builds (UX-DESIGN-SYSTEM-AC17). */
export function createOcashRouter(): Router {
  const routes: RouteRecordRaw[] = []
  if (import.meta.env.VITE_GALLERY === 'true') {
    routes.push({
      path: '/_design',
      component: () => import('@/design-system/gallery/GalleryView.vue'),
    })
  }
  routes.push({ path: '/:pathMatch(.*)*', component: { render: () => null } })
  return createRouter({ history: createWebHistory(), routes })
}
