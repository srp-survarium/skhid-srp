package survarium.buttons
{
   import flash.display.MovieClip;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import survarium.constants.UiSound;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;

   public class TabTextButton extends Button
   {

      public var back:MovieClip;

      public var icon:MovieClip;

      public function TabTextButton()
      {
         super();
         textField.text = "defText";
         if(this.back)
         {
            this.back.stop();
         }
      }

      override public function set data(value:Object) : void
      {
         _data = value;
         invalidate(InvalidationType.DATA);
      }


      override protected function handleMouseRelease(event:MouseEvent) : void
      {
         super.handleMouseRelease(event);
         if(enabled) ExternalInterface.call("sound_play",UiSound.CLICK);
      }

      override protected function configUI() : void
      {
         super.configUI();
         constraintsDisabled = true;
         preventAutosizing = true;
      }

      override protected function updateText() : void
      {
         if(Boolean(_data) && Boolean(this.back))
         {
            if(_data.index != 1)
            {
               this.back.gotoAndStop(1);
            }
            else
            {
               this.back.gotoAndStop(2);
            }
         }
         if(Boolean(_data) && _data.enabled == false)
         {
            enabled = false;
            alpha = 0.4;
            this.icon.gotoAndStop(_data.index);
         }
         else if(Boolean(_data) && Boolean(this.icon))
         {
            // The same five controls are reused after leaving Appearance.
            enabled = true;
            alpha = 1;
            this.icon.gotoAndStop(_data.index + (selected ? 6 : 0));
         }
         if(Boolean(_data) && textField != null)
         {
            textField.text = _data.name;
         }
      }
   }
}
