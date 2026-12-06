<script setup lang="ts">
import OButton from '../../components/OButton.vue'
import OEmptyState from '../../components/OEmptyState.vue'
import OInlineMessage from '../../components/OInlineMessage.vue'
import OPending from '../../components/OPending.vue'
import OSkeleton from '../../components/OSkeleton.vue'

const tones = ['info', 'success', 'warning', 'danger'] as const
</script>

<template>
  <section class="gallery-section" data-section="Feedback">
    <h2>Feedback</h2>
    <section class="gallery-component" data-component="OInlineMessage">
      <h3>OInlineMessage</h3>
      <OInlineMessage v-for="t in tones" :key="t" :tone="t" dismissible>
        A {{ t }} message.
      </OInlineMessage>
      <OInlineMessage tone="danger" details="Code: storage.io">
        ocash couldn't write the book file.
        <template #action><OButton>Try again</OButton></template>
      </OInlineMessage>
    </section>
    <section class="gallery-component" data-component="OEmptyState">
      <h3>OEmptyState</h3>
      <OEmptyState title="No accounts yet" text="Add your first account to start tracking money.">
        <template #actions><OButton variant="primary">Add account</OButton></template>
      </OEmptyState>
    </section>
    <section class="gallery-component" data-component="OPending">
      <h3>OPending</h3>
      <OPending />
      <OPending :progress="40" cancellable />
    </section>
    <section class="gallery-component" data-component="OSkeleton">
      <h3>OSkeleton</h3>
      <OSkeleton :rows="3" />
    </section>
  </section>
</template>
