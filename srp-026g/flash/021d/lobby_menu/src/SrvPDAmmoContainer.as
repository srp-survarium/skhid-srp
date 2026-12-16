package
{
   import flash.display.DisplayObject;
   import flash.events.Event;
   import survarium.ammo.AmmoContainer;
   import survarium.ammo.AmmoShareLite;
   import survarium.constants.AmmoView;

   public dynamic class SrvPDAmmoContainer extends AmmoContainer
   {
      private var plate:DisplayObject;

      public function SrvPDAmmoContainer()
      {
         super();
         plate = getChildAt(0);
         addEventListener(Event.ADDED,rowsChanged);
         addEventListener(Event.REMOVED,rowsChanged);
      }

      private function rowsChanged(e:Event) : void
      {
         if(e.target is SrvAmmoElement) invalidateData();
      }

      override public function set shift(value:int) : void
      {
         if(value == 0 || shift == -575) invalidateData();
         super.shift = value;
      }

      override protected function draw() : void
      {
         super.draw();
         if(shift == -575 || !plate) return;
         var picker:AmmoShareLite = AmmoShareLite.getInstance();
         if(!contains(picker)) return;

         // Preserve the picker's order, skipping disabled placeholders. The
         // same controls keep their slider listeners and selected counts.
         var rows:Array = [];
         var i:int;
         for(i = 0; i < AmmoView.SLOTS; ++i)
         {
            var row:SrvAmmoElement = picker.getAmmoRenderer(i) as SrvAmmoElement;
            if(row && row.parent && row.visible) rows.push(row);
         }
         // Start at the original head/mask row. Two options share the same
         // centres as the weapons above. Three use the full equipment row.
         const rowHeight:int = SrvAmmoElement.SLOT_HEIGHT + 6;
         var columns:int = rows.length == 3 || rows.length > 4 ? 3 : 2;
         picker.x = 11;
         picker.y = 6;
         for(i = 0; i < rows.length; ++i)
         {
            row = rows[i];
            var column:int = i % columns;
            var count:int = Math.min(columns,rows.length - i + column);
            var pitch:int = count == 3 ? 187 : 196;
            row.x = Math.round((552 - SrvAmmoElement.SLOT_WIDTH - (count - 1) * pitch) / 2) + column * pitch;
            row.y = int(i / columns) * rowHeight;
         }

         // Selection happens on each magazine. Crop the original tray before
         // its recessed footer so there is no second weight display.
         btn_apply.visible = btn_cancel.visible = tx_total_label.visible = false;
         btn_apply.focusable = btn_cancel.focusable = false;
         var bottom:int = 13 + Math.ceil(rows.length / columns) * rowHeight;
         plate.y = bottom - 506;
         maskSprite.height = bottom - 6;
      }
   }
}
