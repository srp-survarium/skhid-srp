package survarium.menu
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   import scaleform.clik.controls.Slider;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.SliderEvent;
   
   public class OptionSlider extends MovieClip
   {
      
      public var textField:TextField;
      
      public var textField_value:TextField;
      
      public var slider:Slider;
      
      public function OptionSlider()
      {
         super();
         this.slider.addEventListener(SliderEvent.VALUE_CHANGE,this.onSliderChange);
      }
      
      public function get selectedIndex() : Number
      {
         return this.slider.position;
      }
      
      public function set label(param1:String) : void
      {
         if(this.textField)
         {
            this.textField.text = param1;
         }
      }
      
      public function get value() : Number
      {
         return this.slider.value;
      }
      
      public function set dataProvider(param1:Object) : void
      {
         this.slider.maximum = param1.maximum;
         this.slider.minimum = param1.minimum;
         param1.snapInterval = Math.round(param1.snapInterval / 0.01) * 0.01;
         this.slider.snapInterval = param1.snapInterval;
         this.slider.invalidateData();
      }
      
      public function set selectedIndex(param1:Number) : void
      {
         if(this.slider)
         {
            param1 = Math.round(param1 / 0.01) * 0.01;
            this.slider.position = param1;
            this.slider.invalidateData();
         }
         if(this.textField_value)
         {
            this.textField_value.text = this.slider.position.toString();
         }
      }
      
      protected function onSliderChange(param1:SliderEvent) : void
      {
         this.textField_value.text = this.slider.position.toString();
         dispatchEvent(new IndexEvent(IndexEvent.INDEX_CHANGE));
      }
   }
}

