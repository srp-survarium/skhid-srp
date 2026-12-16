package
{
   import survarium.controls.ItemRendererQSlot;

   public dynamic class SrvItemQuickSlotRenderer extends ItemRendererQSlot
   {
      public function SrvItemQuickSlotRenderer()
      {
         super();
         slider.componentInspectorSetting = true;
         slider.enabled = true;
         slider.enableInitCallback = slider.focusable = false;
         slider.liveDragging = true;
         slider.maximum = 5;
         slider.minimum = 0;
         slider.offsetLeft = slider.offsetRight = 1;
         slider.snapInterval = 0;
         slider.snapping = true;
         slider.value = 0;
         slider.componentInspectorSetting = false;
      }

      // The pips already show the loaded count and the available capacity.
      override protected function updateData() : void
      {
         super.updateData();
         textCount.visible = false;
      }
   }
}
