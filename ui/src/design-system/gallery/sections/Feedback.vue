<script setup lang="ts">
import KButton from '../../components/KButton.vue'
import KEmptyState from '../../components/KEmptyState.vue'
import KInlineMessage from '../../components/KInlineMessage.vue'
import KPending from '../../components/KPending.vue'
import KSkeleton from '../../components/KSkeleton.vue'

const tones = ['info', 'success', 'warning', 'danger'] as const
</script>

<template>
  <section class="gallery-section" data-section="Feedback">
    <h2>Feedback</h2>
    <section class="gallery-component" data-component="KInlineMessage">
      <h3>KInlineMessage</h3>
      <KInlineMessage v-for="t in tones" :key="t" :tone="t" dismissible>
        A {{ t }} message.
      </KInlineMessage>
      <KInlineMessage tone="danger" details="Code: storage.io">
        KuduCash couldn't write the book file.
        <template #action><KButton>Try again</KButton></template>
      </KInlineMessage>
    </section>
    <section class="gallery-component" data-component="KEmptyState">
      <h3>KEmptyState</h3>
      <KEmptyState title="No accounts yet" text="Add your first account to start tracking money.">
        <template #actions><KButton variant="primary">Add account</KButton></template>
      </KEmptyState>
    </section>
    <section class="gallery-component" data-component="KPending">
      <h3>KPending</h3>
      <KPending />
      <KPending :progress="40" cancellable />
    </section>
    <section class="gallery-component" data-component="KSkeleton">
      <h3>KSkeleton</h3>
      <KSkeleton :rows="3" />
    </section>
  </section>
</template>
