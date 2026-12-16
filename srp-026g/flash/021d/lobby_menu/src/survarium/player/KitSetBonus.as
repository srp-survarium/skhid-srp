package survarium.player
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.MouseEvent;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import survarium.data.LocalizationData;

   public final class KitSetBonus extends Sprite
   {
      private var _progress:ArmourProgress;
      public function get progress() : ArmourProgress { return _progress; }

      private var icon:SetEmblem;
      private var count:TextField = new TextField();
      private var title:TextField = new TextField();
      private var detail:Sprite = new Sprite();

      public function KitSetBonus(panel:DisplayObjectContainer, head:DisplayObject, left:Number)
      {
         var row:Rectangle = head.getBounds(panel);
         x = Math.round(left + (row.left-left-86)/2);
         y = Math.round(row.top + (row.height-108)/2);
         name = "setBonus";
         mouseChildren = false;
         var plate:MovieClip = new ToggleFace();
         plate.width = 86;
         plate.height = 108;
         addChild(plate);
         icon = new SetEmblem();
         icon.x = 22;
         icon.y = 5;
         addChild(icon);
         title.width = count.width = 86;
         count.y = 46;
         count.height = 24;
         title.height = 38;
         title.wordWrap = title.multiline = true;
         title.selectable = count.selectable = false;
         addChild(count);
         addChild(title);
         detail.x = x + 91;
         detail.y = y;
         detail.visible = false;
         detail.mouseEnabled = detail.mouseChildren = false;
         var cells:DisplayObject = head;
         while(cells.parent != panel) cells = cells.parent;
         panel.addChildAt(this,panel.getChildIndex(cells)+1);
         panel.addChildAt(detail,panel.getChildIndex(this)+1);
         addEventListener(MouseEvent.ROLL_OVER,showDetail);
         addEventListener(MouseEvent.ROLL_OUT,hideDetail);
      }

      // Mixed outfits can contain several bonus sets. Give the open spot
      // to the nearest complete set. Each item's card shows its own set.
      public function showWorn(worn:Array) : void
      {
         _progress = ArmourProgress.nearest(worn);
         visible = progress != null;
         detail.visible = false;
         while(detail.numChildren) detail.removeChildAt(0);
         if(!progress) return;
         count.text = progress.fraction;
         count.setTextFormat(new TextFormat("Calibri",17,progress.complete ? 0xa8ce78 : 0xe8c085,true,null,null,null,null,"center"));
         title.text = LocalizationData.getName("st_srp_armour_set_bonus");
         title.setTextFormat(new TextFormat("Calibri",14,0xd4d3cc,true,null,null,null,null,"center"));
         title.y = 68 + Math.max(0,int((34-title.textHeight)/2));
         icon.display(progress.complete,42);
         var summary:ArmourSummary = new ArmourSummary(progress);
         var panel:MovieClip = new ToggleFace();
         panel.width = ArmourSummary.WIDTH;
         panel.height = summary.height;
         detail.addChild(panel);
         detail.addChild(summary);
      }

      private function showDetail(e:MouseEvent) : void { detail.visible = visible; }
      private function hideDetail(e:MouseEvent) : void { detail.visible = false; }
   }
}
