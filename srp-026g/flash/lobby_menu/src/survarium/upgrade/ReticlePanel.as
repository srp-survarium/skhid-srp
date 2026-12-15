package survarium.upgrade
{
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import scaleform.clik.events.ButtonEvent;
   import survarium.data.ItemData;
   import survarium.data.LocalizationData;

   // A single editor under the model. The tabs follow the fitted items in slot order.
   // The bottom strip belongs to the second sight, whichever tab is selected.
   public class ReticlePanel extends Sprite
   {
      public static const STEP:String = "reticleStep";
      public static const WIDTH:Number = 896;
      private static const STRIP:int = 56;
      private static const HEIGHT:int = 184;
      private static const ARROW:int = 32;
      private static const ROW:int = 103;
      private static const COLUMN_WIDTHS:Array = [222,144,158,168];
      private static const KEYS:Array = ["PgUp / PgDn","End","Home","Ins / Del"];

      public var title:TextField;
      public var mainTab:SightButton;
      public var secondTab:SightButton;
      public var sideButtons:Array = [];
      public var preview:ReticlePreview = new ReticlePreview();
      public var labels:Array = [];
      public var values:Array = [];
      public var backArrows:Array = [];
      public var nextArrows:Array = [];

      private var controls:Sprite = new Sprite();
      private var singleName:TextField;
      public var sideLabel:TextField;
      public var hint:TextField;
      private var _current:ItemData;
      public var stepped:ReticleChoice;

      public function ReticlePanel()
      {
         super();
         addChild(controls);
         title = addText(controls,"reticleTitle",8,13,142);
         singleName = addText(controls,"singleSight",156,12,722);
         mainTab = addButton("mainSight",156,358);
         secondTab = addButton("secondSight",518,360);
         preview.x = 78;
         preview.y = 119;
         controls.addChild(preview);
         var left:int = 156;
         for each(var stepper:int in ReticleChoice.STEPPERS)
         {
            var w:int = COLUMN_WIDTHS[stepper];
            labels[stepper] = addText(controls,"reticleLabel" + stepper,left,67,w);
            controls.graphics.beginFill(0x04090D,0.8);
            controls.graphics.drawRect(left,ROW,w,38);
            controls.graphics.endFill();
            backArrows[stepper] = addArrow("reticleBack" + stepper,left,false);
            values[stepper] = addText(controls,"reticleValue" + stepper,left + ARROW,ROW + 3,w - ARROW * 2);
            nextArrows[stepper] = addArrow("reticleNext" + stepper,left + w - ARROW,true);
            fit(addText(controls,"reticleKey" + stepper,left,147,w),KEYS[stepper],0x8FA0AA,17);
            left += w + 10;
         }
         sideLabel = addText(this,"sideLabel",8,0,142);
         for each(var side:int in SightPlace.SIDES)
         {
            sideButtons.push(addButton("sideButton" + side,156 + side * 113,111));
         }
         hint = addText(this,"secondSightHint",396,0,482);
      }

      public function get current() : ItemData
      {
         return _current;
      }

      public function get panelHeight() : Number
      {
         return (controls.visible ? HEIGHT : 0) + (sideLabel.visible ? STRIP : 0);
      }

      public function showSights(main:ItemData, second:ItemData, preferSecond:Boolean, side:int, sides:int) : void
      {
         var primary:ItemData = main && main.reticle ? main : null;
         var secondary:ItemData = second && second.reticle ? second : null;
         _current = secondary && (preferSecond || !primary) ? secondary : primary;
         visible = _current != null || second != null;
         controls.visible = _current != null;
         mainTab.visible = secondTab.visible = primary != null && secondary != null;
         sideLabel.visible = hint.visible = second != null;
         var stripY:int = controls.visible ? HEIGHT : 0;
         for each(var index:int in SightPlace.SIDES)
         {
            var button:SightButton = sideButtons[index];
            button.visible = second != null;
            button.y = stripY + 8;
            button.chosen = button.visible && index == side;
            button.enabled = button.visible && (sides & SightPlace.bit(index)) != 0;
            if(button.visible)
            {
               button.text = LocalizationData.getName(SightPlace.labelKey(index));
            }
         }
         if(!visible)
         {
            return;
         }

         graphics.clear();
         plate(0,0,WIDTH,panelHeight,0x03070A);
         plate(2,2,WIDTH - 4,panelHeight - 4,0x344047);
         plate(3,3,WIDTH - 6,panelHeight - 6,0x10191F);
         if(second)
         {
            plate(3,stripY + 2,WIDTH - 6,STRIP - 5,0x090F14);
            sideLabel.y = hint.y = stripY + 12;
            fit(sideLabel,LocalizationData.getName("st_srp_second_sight"),0xDCE2E4,20);
            fit(hint,LocalizationData.getName("st_srp_reticle_switch"),0xB4C0C7,19,"right");
         }
         if(!_current)
         {
            return;
         }

         plate(3,3,WIDTH - 6,52,0x090F14);
         fit(title,LocalizationData.getName("st_srp_reticle_title"),0xDCE2E4,20);
         singleName.visible = !mainTab.visible;
         if(mainTab.visible)
         {
            // Different instances of the same item have independent settings.
            var sameName:Boolean = main.name == second.name;
            mainTab.text = sameName ? LocalizationData.getName("st_srp_scope_slot") : main.name;
            secondTab.text = sameName ? LocalizationData.getName("st_srp_second_sight") : second.name;
            mainTab.chosen = primary == _current;
            secondTab.chosen = secondary == _current;
         }
         else
         {
            fit(singleName,_current.name,0xF5D6A0,22,"left");
         }
         showChoice(_current.reticle);
      }

      // A STEP press asks for a new choice without changing the displayed account state.
      private function showChoice(choice:ReticleChoice) : void
      {
         preview.show(choice);
         for each(var stepper:int in ReticleChoice.STEPPERS)
         {
            fit(labels[stepper],LocalizationData.getName(ReticleChoice.labelKey(stepper)),0xB4C0C7,20);
            fit(values[stepper],choice.text(stepper),0xEFF3F2,22);
            PageArrow(backArrows[stepper]).enabled = choice.canStep(stepper,-1);
            PageArrow(nextArrows[stepper]).enabled = choice.canStep(stepper,1);
         }
      }

      private function plate(x:int, y:int, w:int, h:int, colour:uint) : void
      {
         graphics.beginFill(colour);
         graphics.drawRect(x,y,w,h);
         graphics.endFill();
      }

      private function addButton(id:String, left:int, width:int) : SightButton
      {
         var button:SightButton = new SightButton(width,38);
         button.name = id;
         button.x = left;
         button.y = 9;
         addChild(button);
         return button;
      }

      private static function addText(parent:Sprite, id:String, x:int, y:int, width:int) : TextField
      {
         var field:TextField = new TextField();
         field.name = id;
         field.embedFonts = true;
         field.selectable = field.mouseEnabled = false;
         field.x = x;
         field.y = y;
         field.width = width;
         field.height = 32;
         parent.addChild(field);
         return field;
      }

      private function addArrow(id:String, left:int, right:Boolean) : PageArrow
      {
         var arrow:PageArrow = new PageArrow();
         arrow.name = id;
         arrow.pointRight = right;
         arrow.resizeArrow(ARROW,38);
         arrow.x = left;
         arrow.y = ROW;
         arrow.addEventListener(ButtonEvent.CLICK,onArrow);
         controls.addChild(arrow);
         return arrow;
      }

      private static function fit(field:TextField, text:String, colour:uint, size:int, align:String = "center") : void
      {
         var f:TextFormat = new TextFormat("Calibri",size,colour,true);
         f.align = align;
         field.text = text;
         do
         {
            f.size = size--;
            field.defaultTextFormat = f;
            field.setTextFormat(f);
         }
         while(field.textWidth + 4 > field.width && size >= 12);
      }

      private function onArrow(event:ButtonEvent) : void
      {
         var arrow:PageArrow = event.currentTarget as PageArrow;
         var stepper:int = nextArrows.indexOf(arrow);
         var direction:int = 1;
         if(stepper < 0)
         {
            stepper = backArrows.indexOf(arrow);
            direction = -1;
         }
         if(stepper < 0 || !_current || !arrow.enabled || !_current.reticle.canStep(stepper,direction))
         {
            return;
         }
         stepped = _current.reticle.stepped(stepper,direction);
         dispatchEvent(new Event(STEP));
      }
   }
}
