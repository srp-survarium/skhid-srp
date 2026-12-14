package survarium.buttons
{
   import flash.display.MovieClip;
   import flash.text.TextFieldAutoSize;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   
   public class RewardButton extends Button
   {
      
      protected static const EXPERIENCE:uint = 0;
      
      protected static const REPUTATION:uint = 1;
      
      protected static const MONEY:uint = 2;
      
      protected static const ITEM:uint = 3;
      
      public var icon:MovieClip;
      
      public function RewardButton()
      {
         super();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         textField.autoSize = TextFieldAutoSize.LEFT;
         preventAutosizing = true;
      }
      
      override public function set data(param1:Object) : void
      {
         _data = param1;
         this.updateContent();
         invalidateData();
      }
      
      protected function updateContent() : void
      {
         if(_data.type == MONEY)
         {
            this.icon.gotoAndStop(_data.param == 0 ? 1 : 2);
            this.icon.visible = true;
         }
         else if(_data.type == EXPERIENCE)
         {
            this.icon.gotoAndStop(4);
            this.icon.visible = true;
         }
         else if(_data.type == REPUTATION)
         {
            this.icon.gotoAndStop(5 + _data.param);
            this.icon.visible = true;
         }
         else if(_data.type == ITEM)
         {
            this.icon.visible = false;
         }
         else
         {
            this.icon.visible = false;
         }
         if(_data.type == ITEM)
         {
            if(_data.amount != 1)
            {
               textField.text = String(_data.item_name) + " x" + String(_data.amount);
            }
            else
            {
               textField.text = String(_data.item_name);
            }
         }
         else
         {
            textField.text = String(_data.amount);
         }
      }
      
      protected function getItemData(param1:int) : Object
      {
         return {"name":"GG"};
      }
      
      override protected function draw() : void
      {
         super.draw();
         if(isInvalid(InvalidationType.DATA) && Boolean(_data))
         {
            this.updateContent();
         }
      }
   }
}

