package survarium.buttons
{
   import flash.display.MovieClip;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import survarium.debug.Logger;
   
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
      
      override public function set data(param1:Object) : void
      {
         _data = param1;
         invalidate(InvalidationType.DATA);
      }
      
      override protected function changeFocus() : void
      {
         super.changeFocus();
         if(focused)
         {
            (parent.parent as ButtonBar).invalidate(InvalidationType.SIZE);
         }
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
         if(selected)
         {
            Logger.log(this,String(selected) + _state);
         }
         if(Boolean(_data) && _data.enabled == false)
         {
            enabled = false;
            alpha = 0.4;
            this.icon.gotoAndStop(_data.index);
         }
         else if(Boolean(_data) && Boolean(this.icon))
         {
            this.icon.gotoAndStop(_data.index + (selected ? 6 : 0));
         }
         if(Boolean(_data) && textField != null)
         {
            textField.text = _data.name;
         }
      }
   }
}

