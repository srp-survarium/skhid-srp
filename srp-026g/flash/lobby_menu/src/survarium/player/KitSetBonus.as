package survarium.player
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Bitmap;
   import flash.display.Sprite;
   import flash.geom.Rectangle;
   import survarium.Util;
   import survarium.data.LocalizationData;
   import survarium.data.PropertiesDescriptor;
   import survarium.item.ModificationRolls;

   // One mark beside the helmet. Its card previews what completing this set grants.
   // Stat totals still come from the kit's actual modifiers, never this preview.
   public final class KitSetBonus implements IEffectRows
   {
      // The mark's size.
      private static const ICON:Number = 56;
      private var _view:Sprite = new Sprite();
      private var _tip:WeightTip = new WeightTip();
      private var _progress:ArmourProgress;
      private var _mark:Bitmap = new Bitmap(new SetBonusMark(),"auto",true);
      private var _track:Sprite = new Sprite();

      // `panel`: the kit panel; `head`: its helmet's cell; `left`: where its cells start on the
      // left. The mark is centred in the room between them, on the helmet's row; its tooltip over it.
      public function KitSetBonus(panel:DisplayObjectContainer, head:DisplayObject, left:Number)
      {
         var row:Rectangle = head.getBounds(panel);
         _mark.width = _mark.height = ICON - 8;
         _mark.x = 4;
         _mark.transform.colorTransform = WeightTipRenderer.iconTint();
         _tip.graphics.beginFill(0,0.01);
         _tip.graphics.drawRect(0,0,ICON,ICON);
         _tip.graphics.endFill();
         _view.addChild(_mark);
         _view.addChild(_track);
         _view.addChild(_tip);
         _view.name = "setBonus";
         _view.x = Math.round(left + (row.left - left - ICON) / 2);
         _view.y = Math.round(row.top + (row.height - ICON) / 2);
         _view.visible = false;
         // Over the cells' own container, under what the panel puts over it (the ammunition's list).
         var cells:DisplayObject = head;
         while(cells.parent != panel) cells = cells.parent;
         panel.addChildAt(_view,panel.getChildIndex(cells) + 1);
         _tip.validateNow();
      }

      public function showWorn(worn:Array) : void
      {
         _progress = ArmourProgress.nearest(worn);
         _view.visible = _progress != null;
         _track.graphics.clear();
         if(_progress != null)
         {
            _mark.alpha = _progress.complete ? 1 : .75;
            var step:int = Math.floor(ICON / _progress.total);
            var left:int = Math.round((ICON - step * _progress.total) / 2);
            for(var i:int = 0; i < _progress.total; i++)
            {
               _track.graphics.beginFill(i < _progress.count ? 0x98BF70 : 0x626966);
               _track.graphics.drawRect(left + i * step + 1,ICON - 4,step - 2,3);
               _track.graphics.endFill();
            }
         }
         _tip.updateEffects(_view.visible ? this : null);
      }

      public function get progress() : ArmourProgress { return _progress; }

      public function get title() : String
      {
         return LocalizationData.getName("st_srp_armour_set_bonus") + "   " + _progress.fraction;
      }

      public function get titleValue() : String { return _progress.fraction; }
      public function get titleStyle() : String { return _progress.complete ? "green" : "highlight"; }

      // A line a bonus, as an item's card has it: its modifier icon, the property's name, the value
      // green a gain, red a loss (a set's line rolls nothing).
      public function rows() : Array
      {
         var properties:PropertiesDescriptor = PropertiesDescriptor.getPropertiesDescriptor("properties");
         var rows:Array = [];
         for each(var line:Object in properties != null ? _progress.lines : [])
         {
            var description:Object = properties.getPropertyDescription(line.prop);
            if(description == null) continue;
            // A whole set can change a rule. The packed step has no percentage to show.
            if(line.prop == 206)
            {
               rows.push({icon:line.icon,label:description.prop_name,
                  value:Util.styledChar(LocalizationData.getName("st_srp_green_medkit_result"),_progress.complete ? "green" : "white")});
               continue;
            }
            rows.push({icon:line.icon,label:description.prop_name,value:Util.styledChar(ModificationRolls.format(description,line.value),_progress.complete ? ModificationRolls.plainStyle(description,line.value) : "white")});
         }
         // Its skill points (set-skill-points.md): "Technical skill points  +5", with the tree's tab emblem.
         var points:Object = _progress.skillPoints;
         if(points != null)
         {
            rows.push({tree:points.tree,label:LocalizationData.getName(points.text),value:Util.styledChar("+" + points.points,_progress.complete ? "green" : "white")});
         }
         return rows;
      }
   }
}
