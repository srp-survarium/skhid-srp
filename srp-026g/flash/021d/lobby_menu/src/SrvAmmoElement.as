package
{
   import flash.events.Event;
   import survarium.ammo.AmmoShareLite;
   import survarium.ammo.AmmoSlider;
   import survarium.data.ItemData;
   import survarium.ammo.AmmoShareElement;

   public dynamic class SrvAmmoElement extends AmmoShareElement
   {
      public static const SLOT_WIDTH:int = 178;
      public static const SLOT_HEIGHT:int = 128;

      override public function get width() : Number { return SLOT_WIDTH; }
      override public function get height() : Number { return SLOT_HEIGHT; }

      override public function disable() : void
      {
         super.disable();
         visible = false;
      }

      override public function setData(item:ItemData = null, applyCount:Boolean = false) : void
      {
         weaponSlot.center = true;
         super.setData(item,applyCount);
         // The 0.21 glyph is 20 px wide. AmmoSlider puts the first glyph
         // two pixels into its track. Centre the whole row, including the
         // unavailable positions, so changing a count cannot move the track.
         var count:int = Math.max(1,slider.maximum / slider.snapInterval);
         var pitch:int = Math.min(26,Math.floor(156 / count));
         slider.shiftInterval = pitch - 20;
         slider.x = Math.round((SLOT_WIDTH - 20 - (count - 1) * pitch) / 2) - 2;
         slider.y = 90;
         slider.invalidate("settings");
         visible = true;
         // A soft update can reuse every renderer and still reassign the
         // picker's default coordinates without an ADDED event.
         if(_owner && _owner.parent is SrvPDAmmoContainer)
            SrvPDAmmoContainer(_owner.parent).invalidateData();
      }

      override protected function showMagazineCount() : void
      {
         super.showMagazineCount();
         textField.visible = false;
         textFieldEquipped.visible = false;
         stepper_backpack.visible = stepper_backpack.focusable = false;
      }

      private function choose(e:Event) : void
      {
         if(_owner is AmmoShareLite && visible)
            AmmoShareLite(_owner).chooseMagazines();
      }

      public function SrvAmmoElement()
      {
         super();
         slider.addEventListener(AmmoSlider.CHOSEN,choose);
         this.__setProp_stepper_storage_SrvAmmoElement_contewnt_0();
         this.__setProp_backpack_label_SrvAmmoElement_contewnt_0();
         this.__setProp_stepper_backpack_SrvAmmoElement_contewnt_0();
         this.__setProp_slider_SrvAmmoElement_contewnt_0();
      }

      internal function __setProp_stepper_storage_SrvAmmoElement_contewnt_0() : *
      {
         try
         {
            stepper_storage["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         stepper_storage.enabled = false;
         stepper_storage.enableInitCallback = false;
         stepper_storage.focusable = true;
         stepper_storage.maximum = 0;
         stepper_storage.minimum = 0;
         stepper_storage.stepSize = 1;
         stepper_storage.value = 0;
         stepper_storage.visible = true;
         try
         {
            stepper_storage["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }

      internal function __setProp_backpack_label_SrvAmmoElement_contewnt_0() : *
      {
         try
         {
            backpack_label["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         backpack_label.autoSize = "none";
         backpack_label.enabled = false;
         backpack_label.enableInitCallback = false;
         backpack_label.text = "";
         backpack_label.visible = true;
         try
         {
            backpack_label["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }

      internal function __setProp_stepper_backpack_SrvAmmoElement_contewnt_0() : *
      {
         try
         {
            stepper_backpack["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         stepper_backpack.enabled = false;
         stepper_backpack.enableInitCallback = false;
         stepper_backpack.focusable = true;
         stepper_backpack.maximum = 0;
         stepper_backpack.minimum = 0;
         stepper_backpack.stepSize = 1;
         stepper_backpack.value = 0;
         stepper_backpack.visible = false;
         try
         {
            stepper_backpack["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }

      internal function __setProp_slider_SrvAmmoElement_contewnt_0() : *
      {
         try
         {
            slider["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         slider.enabled = true;
         slider.enableInitCallback = false;
         slider.focusable = true;
         slider.liveDragging = true;
         slider.maximum = 100;
         slider.minimum = 0;
         slider.offsetLeft = 1;
         slider.offsetRight = 1;
         slider.snapInterval = 0;
         slider.snapping = true;
         slider.value = 0;
         slider.visible = true;
         try
         {
            slider["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}
