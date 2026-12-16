package
{
   import flash.utils.Dictionary;
   import panel_fla.modifiersContainer_13;
   import scaleform.clik.events.ButtonEvent;
   import survarium.data.ItemData;
   import survarium.data.LocalizationData;
   import survarium.upgrade.UpgradeSlot;
   import survarium.upgrade.UpgradeWindow;

   public dynamic class SrvModifiersControlReskin extends UpgradeWindow
   {
      private static const SPAN:int = modifiersContainer_13.SPAN;
      private static const ROW:int = 144;

      override protected function configUI() : void
      {
         super.configUI();
         container.dismiss.addEventListener(ButtonEvent.CLICK,onDismiss);
         _pagePrev.x = 7;
         _pageNext.x = SPAN - 79;
         _pagePrev.y = _pageNext.y = 5;
      }

      private function onDismiss(event:ButtonEvent) : void
      {
         closePopup();
      }

      override protected function showTitle(title:String, withArrows:Boolean) : void
      {
         super.showTitle(title,withArrows);
         container.textField.x = withArrows ? 33 : 46;
         container.textField.width = withArrows ? _pageNext.x - 33 : SPAN - 92;
         UpgradeWindow.fitText(container.textField,title,container.textField.width - 4);
         container.textField.y = Math.round((40 - container.textField.textHeight) / 2) - 3;
      }

      override public function setData(item:ItemData, resetSlots:Boolean = true, page:int = -1) : void
      {
         // Capture the authored places before the first compact tray. The
         // other page uses them to space its slots and arrow controls.
         if(!_slotPlaces)
         {
            _slotPlaces = new Dictionary();
            for each(var slot:UpgradeSlot in _slots)
               _slotPlaces[slot] = [slot.x,slot.y,slot.scaleX,slot.scaleY];
         }
         super.setData(item,resetSlots,page);
         container.x = parent["inventory_list"].x - x - SPAN;
         if(item && !UpgradeWindow.isWeaponCategory(int(item.category)))
         {
            arrange([decalSlot,decalSlot1,decalSlot2,camoSlot],0);
            if(!item.decalAvailable)
            {
               infoContainer.infoDescr.text = LocalizationData.getName("modification_screen_hint");
               infoContainer.background.height = infoContainer.infoDescr.textHeight + 24;
            }
         }
      }

      override protected function showPage(page:int, selectFilter:Boolean) : void
      {
         super.showPage(page,selectFilter);
         // Size both pages for this item's larger set of slots. Keep the
         // space for the side selector even before its item is fitted.
         var accessories:int = _attachmentSlots.length * ROW;
         if(_attachmentSlots.indexOf(secondSightSlot) >= 0)
            accessories += SIDE_BUTTON_HEIGHT + SIDE_BUTTON_GAP;
         var appearance:int = (weaponDecals() + (_data.camoAvailable > 0 ? 1 : 0)) * ROW;
         arrange(page == UpgradeWindow.PAGE_APPEARANCE ? [decalSlot,decalSlot1,decalSlot2] : _attachmentSlots,
            Math.max(accessories,appearance));
      }

      private function arrange(slots:Array, span:int) : void
      {
         var used:int = 0;
         var slot:UpgradeSlot;
         for each(slot in slots)
            if(slot.visible) used += ROW + (slot == secondSightSlot ? SIDE_BUTTON_HEIGHT + SIDE_BUTTON_GAP : 0);
         span = Math.max(span,used);
         var y:int = 50 + int((span - used) / 2);
         for each(slot in slots)
         {
            if(!slot.visible) continue;
            placeSlot(slot,[SPAN / 2 - (SQUARE_LEFT + SQUARE_SIZE / 2),y,1,1]);
            y += ROW;
            if(slot == secondSightSlot)
            {
               placeSideButtons();
               y += SIDE_BUTTON_HEIGHT + SIDE_BUTTON_GAP;
            }
         }
         btnCancel.y = 54 + span;
         container.background.height = btnCancel.y + 50;
      }
   }
}
